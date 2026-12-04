"""Compare the public xxHash ELF/C ABI to Ubuntu's packaged 0.8.3 library."""
import ctypes as C
from pathlib import Path
import random
import subprocess
import sys

Ptr, Length, U64, U32, Code = C.c_void_p, C.c_size_t, C.c_uint64, C.c_uint32, C.c_int

class U128(C.Structure):
    _fields_ = [("low", U64), ("high", U64)]
    def __eq__(self, other):
        return (self.low, self.high) == (other.low, other.high)

def exports(path):
    lines = subprocess.check_output(["nm", "-D", "--defined-only", path], text=True).splitlines()
    return {line.split()[-1] for line in lines}

class Library:
    def __init__(self, path):
        self.lib = C.CDLL(path)
        self.functions = {}

    def call(self, name, kind, signature, *args):
        if name not in self.functions:
            fn = getattr(self.lib, name)
            fn.restype, fn.argtypes = kind, signature
            self.functions[name] = fn
        return self.functions[name](*args)

def main(stock, replacement):
    names = exports(stock)
    assert names == exports(replacement), names.symmetric_difference(exports(replacement))
    old, new = [Library(path) for path in (stock, replacement)]
    libs = (old, new)
    rng = random.Random(98)
    payload = rng.randbytes(131082)
    sizes = [0, 1, 3, 4, 7, 8, 9, 15, 16, 17, 31, 32, 33, 63, 64, 65, 95, 128, 129,
             135, 136, 239, 240, 241, 255, 256, 257, 1023, 1024, 1025, 2048, 4096, 131072]
    secrets = [rng.randbytes(size) for size in (136, 173, 192, 257)]
    seeds = [0, 1, 0x123456789abcdef0, 0xffffffffffffffff]
    compared = 0

    def check(name, kind, signature, *args):
        nonlocal compared
        result, expected = (lib.call(name, kind, signature, *args) for lib in (new, old))
        assert result == expected, (name, tuple(len(a) if type(a) is bytes else a for a in args), result, expected)
        compared += 1
        return result

    assert check("XXH_versionNumber", U32, ()) == 803
    check("XXH_featureTest", Code, ())
    for bits, result_type in ((32, U32), (64, U64), (128, U128)):
        classic = f"XXH{bits}"
        canonical = f"{classic}_canonicalFromHash"
        parse = f"{classic}_hashFromCanonical"
        for n in sizes:
            data = payload[7:7+n] if n else None
            for seed in seeds:
                value = check(classic, result_type, (Ptr, Length, U32 if bits == 32 else U64), data, n, seed)
                byteslots = [C.create_string_buffer(bits//8) for _ in libs]
                for lib, slot in zip(libs, byteslots):
                    lib.call(canonical, None, (Ptr, result_type), slot, value)
                assert byteslots[0].raw == byteslots[1].raw
                assert check(parse, result_type, (Ptr,), byteslots[0]) == value
                if bits == 128:
                    other = U128(value.low, (value.high + 1) & ((1 << 64)-1))
                    assert check("XXH128_isEqual", Code, (U128, U128), value, value)
                    assert check("XXH128_cmp", Code, (Ptr, Ptr), C.byref(value), C.byref(other)) in (-1, 1)

    for bits, result_type in ((64, U64), (128, U128)):
        name = f"XXH3_{bits}bits"
        for n in sizes:
            for offset in (0, 1, 7):
                data = payload[offset:offset+n] if n else None
                for suffix in ("", "_dispatch"):
                    check(name+suffix, result_type, (Ptr, Length), data, n)
                for seed in seeds:
                    for suffix in ("_withSeed", "_withSeed_dispatch"):
                        check(name+suffix, result_type, (Ptr, Length, U64), data, n, seed)
                for secret in secrets:
                    for suffix in ("_withSecret", "_withSecret_dispatch"):
                        check(name+suffix, result_type, (Ptr, Length, Ptr, Length), data, n, secret, len(secret))
                    for seed in seeds:
                        check(name+"_withSecretandSeed", result_type, (Ptr, Length, Ptr, Length, U64),
                              data, n, secret, len(secret), seed)

    def digest_with(lib, bits, data, chunk, mode, seed, secret):
        prefix = f"XXH{bits}" if bits in (32, 64) else "XXH3"
        stream = prefix if bits in (32, 64) else "XXH3_64bits"
        result_type = U32 if bits == 32 else U64
        state = lib.call(prefix+"_createState", Ptr, ())
        clone = lib.call(prefix+"_createState", Ptr, ())
        assert state and clone
        try:
            args = {
                "default": ("_reset", (Ptr,), (state,)),
                "seed": ("_reset_withSeed", (Ptr, U64), (state, seed)),
                "secret": ("_reset_withSecret", (Ptr, Ptr, Length), (state, secret, len(secret))),
                "both": ("_reset_withSecretandSeed", (Ptr, Ptr, Length, U64), (state, secret, len(secret), seed)),
                "classic": ("_reset", (Ptr, result_type), (state, seed)),
            }
            suffix, signature, arguments = args[mode]
            assert lib.call(stream+suffix, Code, signature, *arguments) == 0
            update = stream+"_update" if bits in (32,64) else "XXH3_128bits_update_dispatch"
            digest = stream+"_digest"
            assert lib.call(update, Code, (Ptr, Ptr, Length), state, None, 0) == 0
            cut = len(data)//2
            for offset in range(0,cut,chunk):
                part = data[offset:min(cut,offset+chunk)]
                assert lib.call(update, Code, (Ptr, Ptr, Length), state, part,len(part)) == 0
            interim = lib.call(digest, result_type, (Ptr,), state)
            lib.call(prefix+"_copyState", None, (Ptr, Ptr), clone,state)
            for offset in range(cut,len(data),chunk):
                part = data[offset:min(len(data),offset+chunk)]
                assert lib.call(update, Code, (Ptr, Ptr, Length), clone,part,len(part)) == 0
            assert interim == lib.call(digest, result_type, (Ptr,), state)
            low = lib.call(digest, result_type, (Ptr,), clone)
            if bits == 3:
                high = lib.call("XXH3_128bits_digest", U128, (Ptr,), clone)
                return low, high
            return low
        finally:
            for pointer in (clone, state):
                assert lib.call(prefix+"_freeState", Code, (Ptr,), pointer) == 0

    for mode in ("classic", "default", "seed", "secret", "both"):
        for bits in ((32, 64) if mode == "classic" else (3,)):
            for n in sizes:
                for chunk in (7, 64, 259, 4096):
                    for seed in (0, seeds[2]):
                        data = payload[1:1+n]
                        secret = secrets[n%len(secrets)]
                        result, expected = [digest_with(lib, bits, data, chunk, mode, seed, secret) for lib in (new, old)]
                        assert result == expected, (bits,mode,n,chunk,seed)
                        compared += 1

    for size in (135, 136, 137, 192, 257, 1024):
        for n in (0, 1, 3, 16, 136, 192, 999):
            pair = [C.create_string_buffer(size) for _ in libs]
            status = [lib.call("XXH3_generateSecret",Code,(Ptr,Length,Ptr,Length), buf,size,payload[:n],n)
                      for lib,buf in zip(libs,pair)]
            assert status[0] == status[1] and pair[0].raw == pair[1].raw, (size,n)
            compared += 1
    for seed in seeds:
        pair = [C.create_string_buffer(192) for _ in libs]
        for lib, buf in zip(libs,pair):
            lib.call("XXH3_generateSecret_fromSeed",None,(Ptr,U64),buf,seed)
        assert pair[0].raw == pair[1].raw
        compared += 1
    for name in ("XXH32_freeState","XXH64_freeState","XXH3_freeState","XXH3_64bits_reset","XXH3_128bits_reset"):
        check(name,Code,(Ptr,),None)
    print(f"PASS {len(names)} ABI symbols, {compared} differential checks against Ubuntu libxxhash0 0.8.3.")

if __name__ == "__main__":
    main(*(str(Path(arg).resolve()) for arg in sys.argv[1:]))
