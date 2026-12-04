"""Small functional model of the integer instructions used by this ROM, without an MMU, ELs or timing."""
import re


def decode(text):
    op, _, tail = text.partition(' ')
    return op, re.split(r',\s*(?![^\[]*\])', tail) if tail else []


def bits(width):
    return (1 << width) - 1


def width(reg):
    return 32 if reg.startswith('w') else 64


class CPU:
    def __init__(self, board, code):
        self.board = board
        self.code = code
        self.regs = [0] * 31
        self.sp = 0
        self.pc = 0
        self.flags = 0
        self.steps = 0
        self.visited = set()
        self.low_sp = 0x40400000

    def get(self, operand):
        if operand.startswith('#'):
            return int(operand[1:], 0)
        if operand in ('wzr', 'xzr'):
            return 0
        if operand == 'sp':
            return self.sp
        if not re.fullmatch(r'[wx](?:[12]?[0-9]|30)', operand):
            raise ValueError(f'unknown register {operand}')
        return self.regs[int(operand[1:])] & bits(width(operand))

    def put(self, reg, value):
        if reg in ('wzr', 'xzr'):
            return
        value &= bits(width(reg))
        if reg == 'sp':
            assert 0x403f9000 <= value <= 0x40400000 and value % 16 == 0, f'stack {value:#x}'
            self.sp = value
            self.low_sp = min(self.low_sp, value)
        else:
            self.regs[int(reg[1:])] = value

    def operand(self, args):
        value = self.get(args[0])
        if len(args) == 1:
            return value
        transform = args[1].split()
        if transform[0] in ('uxtw', 'uxth'):
            value &= bits(32 if transform[0] == 'uxtw' else 16)
            return value << (self.get(transform[1]) if len(transform) > 1 else 0)
        if transform[0] == 'lsl':
            return value << self.get(transform[1])
        if transform[0] == 'lsr':
            return value >> self.get(transform[1])
        raise ValueError(f'unknown operand modifier {args}')

    def compare(self, a, b, n, subtract=True):
        mask = bits(n)
        sign = 1 << (n - 1)
        a, b = a & mask, b & mask
        whole = a - b if subtract else a + b
        out = whole & mask
        carry = a >= b if subtract else whole > mask
        overflow = bool((a ^ b if subtract else ~(a ^ b)) & (a ^ out) & sign)
        self.flags = 8 * bool(out & sign) + 4 * (out == 0) + 2 * carry + overflow
        return out

    def cond(self, name):
        n, z, c, v = (bool(self.flags & flag) for flag in (8, 4, 2, 1))
        return {'eq':z, 'ne':not z, 'cs':c, 'hs':c, 'cc':not c, 'lo':not c,
                'hi':c and not z, 'ls':not c or z, 'gt':not z and n == v,
                'ge':n == v, 'lt':n != v, 'le':z or n != v, 'mi':n, 'pl':not n}[name]

    def memory(self, op, args):
        pair = op in ('ldp', 'stp')
        reg_count = 2 if pair else 1
        specification = args[reg_count]
        fields = specification.strip('[]!').split(', ')
        base = fields[0]
        address = self.get(base)
        if len(fields) > 1:
            address += self.operand(fields[1:])
        if specification.endswith('!'):
            self.put(base, address)
        size = 1 if op.endswith('b') else 2 if op.endswith('h') else width(args[0]) // 8
        for index, reg in enumerate(args[:reg_count]):
            loc = address + index * size
            if op.startswith('ld'):
                self.put(reg, self.board.read(loc, size))
            else:
                self.board.write(loc, size, self.get(reg))
        if len(args) > reg_count + 1:
            self.put(base, address + self.get(args[-1]))

    def step(self):
        here = self.pc
        op, a = self.code[here]
        self.steps += 1
        self.visited.add(here)
        self.pc = here + 4
        g, w = self.get, self.put
        if op.startswith(('ldr', 'str', 'ldur', 'stur')) or op in ('ldp', 'stp'):
            self.memory(op, a)
        elif op in ('b', 'bl') or op.startswith('b.'):
            if op == 'bl':
                w('x30', self.pc)
            if op in ('b', 'bl') or self.cond(op[2:]):
                self.pc = here + g(a[0])
        elif op in ('br', 'ret'):
            self.pc = g(a[0] if a else 'x30')
        elif op in ('cbz', 'cbnz', 'tbz', 'tbnz'):
            test = g(a[0]) if op.startswith('c') else g(a[0]) & (1 << g(a[1]))
            if bool(test) == ('nz' in op):
                self.pc = here + g(a[-1])
        elif op == 'mov':
            w(a[0], g(a[1]))
        elif op == 'movk':
            shift = g(a[2].split()[1]) if len(a) > 2 else 0
            w(a[0], (g(a[0]) & ~(65535 << shift)) | (g(a[1]) << shift))
        elif op in ('cmp', 'cmn', 'ccmp'):
            if op == 'ccmp' and not self.cond(a[3]):
                self.flags = g(a[2])
            else:
                right = g(a[1]) if op == 'ccmp' else self.operand(a[1:])
                self.compare(g(a[0]), right, width(a[0]), op != 'cmn')
        elif op == 'subs':
            w(a[0], self.compare(g(a[1]), self.operand(a[2:]), width(a[0])))
        elif op == 'tst':
            value = (g(a[0]) & self.operand(a[1:])) & bits(width(a[0]))
            self.flags = 8 * bool(value >> (width(a[0]) - 1)) + 4 * (value == 0)
        elif op in ('add', 'sub', 'and', 'orr', 'eor', 'orn', 'bic'):
            left, right = g(a[1]), self.operand(a[2:])
            result = {'add': left + right, 'sub': left - right, 'and': left & right,
                      'orr': left | right, 'eor': left ^ right, 'orn': left | ~right, 'bic': left & ~right}
            w(a[0], result[op])
        elif op in ('lsl', 'lsr'):
            val, shift = g(a[1]), g(a[2]) % width(a[0])
            w(a[0], val << shift if op == 'lsl' else val >> shift)
        elif op == 'mvn':
            w(a[0], ~g(a[1]))
        elif op in ('ubfx', 'ubfiz'):
            value, shift, length = map(g, a[1:])
            w(a[0], (value >> shift) & bits(length) if op == 'ubfx' else (value & bits(length)) << shift)
        elif op == 'bfi':
            old, value, shift, count = map(g, a)
            mask = bits(count) << shift
            w(a[0], (old & ~mask) | ((value << shift) & mask))
        elif op in ('umull', 'mul'):
            w(a[0], g(a[1]) * g(a[2]))
        elif op == 'msub':
            w(a[0], g(a[3]) - g(a[1]) * g(a[2]))
        elif op in ('cset', 'cinc', 'csel', 'csinc'):
            matched = self.cond(a[-1])
            if op == 'cset':
                value = int(matched)
            elif op == 'cinc':
                value = g(a[1]) + int(matched)
            else:
                value = g(a[1]) if matched else g(a[2]) + int(op == 'csinc')
            w(a[0], value)
        elif op not in ('dmb', 'nop'):
            raise ValueError(f'unsupported instruction {op} {a} at {here:#x}')
