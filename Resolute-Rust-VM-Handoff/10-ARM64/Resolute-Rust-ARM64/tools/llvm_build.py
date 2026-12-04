"""Use the installed LLVM C API. Only reloc-free compiler-generated .text enters the ROM."""
import ctypes as C
from ctypes.util import find_library
import os
from pathlib import Path
import re
import struct

P,S,I,U,Z=C.c_void_p,C.c_char_p,C.c_int,C.c_uint,C.c_size_t
PP,PS=C.POINTER(P),C.POINTER(S)

class LLVM:
    def __init__(self,library=None):
        self.library=library or os.environ.get("RESOLUTE_LLVM") or next((p for n in (22,21,20,19) if (p:=find_library(f"LLVM-{n}"))),None)
        if not self.library: raise RuntimeError("a shared libLLVM 19–22 is required")
        self.lib=C.CDLL(self.library)
        self.triple=b"aarch64-unknown-none"
        self.cpu=b"cortex-a53"
        self.features=b"-neon,-fp-armv8"
        arch="AArch64"
        for c in ("TargetInfo","Target","TargetMC","AsmPrinter","Disassembler"):
            self.call("LLVMInitialize"+arch+c,None,[])
        t,msg=P(),S()
        self.check(self.call("LLVMGetTargetFromTriple",I,[S,PP,PS],self.triple,C.byref(t),C.byref(msg)),msg)
        self.tm=self.call("LLVMCreateTargetMachine",P,[P,S,S,S,I,I,I],t,self.triple,self.cpu,self.features,2,1,0)

    def call(self,name,ret,types,*args):
        f=getattr(self.lib,name);f.argtypes=types;f.restype=ret
        return f(*args)

    def check(self,rc,msg):
        if rc: raise ValueError(msg.value.decode())

    def emit(self,text,out):
        b=text.encode()
        ctx=self.call("LLVMContextCreate",P,[])
        buf=self.call("LLVMCreateMemoryBufferWithMemoryRangeCopy",P,[S,Z,S],b,len(b),b"resolute")
        mod,msg=P(),S()
        self.check(self.call("LLVMParseIRInContext",I,[P,P,PP,PS],ctx,buf,C.byref(mod),C.byref(msg)),msg)
        self.call("LLVMSetTarget",None,[P,S],mod,self.triple)
        layout=self.call("LLVMCreateTargetDataLayout",P,[P],self.tm)
        self.call("LLVMSetModuleDataLayout",None,[P,P],mod,layout)
        self.call("LLVMDisposeTargetData",None,[P],layout)
        self.check(self.call("LLVMVerifyModule",I,[P,I,PS],mod,2,C.byref(msg)),msg)
        opts=self.call("LLVMCreatePassBuilderOptions",P,[])
        err=self.call("LLVMRunPasses",P,[P,S,P,P],mod,b"always-inline,function(mem2reg,instcombine,simplifycfg)",self.tm,opts)
        self.call("LLVMDisposePassBuilderOptions",None,[P],opts)
        if err: raise ValueError(self.call("LLVMGetErrorMessage",S,[P],err).decode())
        self.check(self.call("LLVMVerifyModule",I,[P,I,PS],mod,2,C.byref(msg)),msg)
        self.check(self.call("LLVMTargetMachineEmitToFile",I,[P,P,S,I,PS],self.tm,mod,os.fsencode(out),1,C.byref(msg)),msg)
        self.call("LLVMDisposeModule",None,[P],mod); self.call("LLVMContextDispose",None,[P],ctx)

    def disassemble(self,code,base=0):
        dc=self.call("LLVMCreateDisasmCPUFeatures",P,[S,S,S,P,I,P,P],self.triple,self.cpu,self.features,None,0,None,None)
        if not dc: raise ValueError("missing target disassembler")
        raw=(C.c_ubyte*len(code)).from_buffer_copy(code)
        result=[]
        for pos in range(0,len(code),4):
            line=C.create_string_buffer(180)
            count=self.call("LLVMDisasmInstruction",Z,[P,P,C.c_uint64,C.c_uint64,P,Z],dc,
                            C.byref(raw,pos),len(code)-pos,base+pos,line,len(line))
            if count!=4: raise ValueError(f"bad A64 instruction at {base+pos:#x}")
            result.append(" ".join(line.value.decode().split()))
        self.call("LLVMDisasmDispose",None,[P],dc)
        return result

def section_text(path,entry):
    b=Path(path).read_bytes()
    if b[:7]!=b"\x7fELF\x02\x01\x01" or struct.unpack_from("<HH",b,16)!=(1,183):
        raise ValueError("expected AArch64 ELF relocatable")
    off,=struct.unpack_from("<Q",b,40)
    step,n,k=struct.unpack_from("<HHH",b,58)
    if step!=64 or off+n*step>len(b): raise ValueError("bad ELF section table")
    ss=[struct.unpack_from("<IIQQQQIIQQ",b,off+step*i) for i in range(n)]
    def data(s):
        if s[4]+s[5]>len(b): raise ValueError("ELF section extends beyond file")
        return b[s[4]:s[4]+s[5]]
    names=data(ss[k])
    def name(s): return names[s[0]:].split(b"\0",1)[0]
    index,code=next((i,s) for i,s in enumerate(ss) if name(s)==b".text")
    for s in ss:
        if s[1] in (4,9) and s[7]==index and s[5]: raise ValueError("unresolved text relocation")
        if s[2]&2 and s[5] and s!=code and name(s)!=b".eh_frame": raise ValueError(f"unexpected allocated section {name(s)!r}")
    sym=next(s for s in ss if s[1]==2)
    nm=data(ss[sym[6]]); found=False
    for at,info,_,i,v,sz in struct.iter_unpack("<IBBHQQ",data(sym)):
        label=nm[at:].split(b"\0",1)[0]
        if label and not i: raise ValueError(f"undefined symbol {label!r}")
        if label==entry.encode() and info&15==2 and i==index:
            if v or not sz: raise ValueError("bad entry position")
            found=True
    if not found: raise ValueError(f"missing {entry}")
    return data(code)

def lower_reset(ir,base,main):
    m=re.search(r"define [^\n]*void @reset\(\)[^\n]*\{\s*(?:[A-Za-z0-9_.]+:)?\s*(.*?)\n\}",ir,re.S)
    if not m: raise ValueError("missing reset")
    ops=[l.split(";",1)[0].strip() for l in m[1].splitlines()];ops=[v for v in ops if v]
    arg=re.fullmatch(r"(?:tail )?call void @resolute_init_stack\(i32 (?:noundef )?(\d+)\)(?: #[0-9]+)?",ops[0]) if len(ops)==3 else None
    if not arg or not re.fullmatch(r"(?:tail )?call void @firmware_main\(\)(?: #[0-9]+)?",ops[1]) or ops[2]!="unreachable":
        raise ValueError("unsupported Rust reset IR")
    top=base+int(arg[1])
    if int(arg[1])!=0x7000 or top%16: raise ValueError("unexpected boot stack bounds")
    return f"""declare void @llvm.write_register.i64(metadata, i64)
define void @reset() noreturn nounwind {{
  call void @llvm.write_register.i64(metadata !0, i64 {top})
  musttail call void inttoptr (i64 {main} to ptr)() nounwind
  ret void
}}
!0 = !{{!"sp"}}
"""
