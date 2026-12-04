; ModuleID = 'resolute_rom_transition.2014a42380b55bc-cgu.0'
source_filename = "resolute_rom_transition.2014a42380b55bc-cgu.0"
target datalayout = "e-m:e-p:32:32-p270:32:32-p271:32:32-p272:64:64-i128:128-f64:32:64-f80:32-n8:16:32-S128"
target triple = "i386-unknown-none-code16"

; Function Attrs: noredzone noreturn nounwind optsize
define dso_local void @firmware_main() unnamed_addr #0 section ".firmware" {
start:
  store volatile i64 0, ptr inttoptr (i32 1536 to ptr), align 512
  store volatile i64 58434644969848831, ptr inttoptr (i32 1544 to ptr), align 8
  store volatile i64 58425848876826623, ptr inttoptr (i32 1552 to ptr), align 16
  store volatile i16 23, ptr inttoptr (i32 1568 to ptr), align 32
  store volatile i16 1536, ptr inttoptr (i32 1570 to ptr), align 2
  store volatile i16 0, ptr inttoptr (i32 1572 to ptr), align 4
  store volatile i8 84, ptr inttoptr (i32 1280 to ptr), align 256
  tail call void @resolute_enter_protected(i32 noundef 1568, i32 noundef -53248, i16 noundef zeroext 8) #1
  unreachable
}

; Function Attrs: noredzone noreturn nounwind optsize
declare dso_local void @resolute_enter_protected(i32 noundef, i32 noundef, i16 noundef zeroext) unnamed_addr #0

attributes #0 = { noredzone noreturn nounwind optsize "target-cpu"="i386" "target-features"="-aes,-avx,-avx10.1,-avx10.2,-avx2,-avx512bf16,-avx512bitalg,-avx512bw,-avx512cd,-avx512dq,-avx512f,-avx512fp16,-avx512ifma,-avx512vbmi,-avx512vbmi2,-avx512vl,-avx512vnni,-avx512vp2intersect,-avx512vpopcntdq,-avxifma,-avxneconvert,-avxvnni,-avxvnniint16,-avxvnniint8,-f16c,-fma,-fma4,-gfni,-kl,-pclmul,-sha,-sha512,-sm3,-sm4,-sse,-sse2,-sse3,-sse4.1,-sse4.2,-sse4a,-ssse3,-vaes,-vpclmulqdq,-widekl,-xop,-aes,-avx,-avx10.1,-avx10.2,-avx2,-avx512bf16,-avx512bitalg,-avx512bw,-avx512cd,-avx512dq,-avx512f,-avx512fp16,-avx512ifma,-avx512vbmi,-avx512vbmi2,-avx512vl,-avx512vnni,-avx512vp2intersect,-avx512vpopcntdq,-avxifma,-avxneconvert,-avxvnni,-avxvnniint16,-avxvnniint8,-f16c,-fma,-fma4,-gfni,-kl,-pclmul,-sha,-sha512,-sm3,-sm4,-sse2,-sse3,-sse4.1,-sse4.2,-sse4a,-ssse3,-vaes,-vpclmulqdq,-widekl,-xop,+soft-float" }
attributes #1 = { noreturn nounwind }

!llvm.ident = !{!0}

!0 = !{!"rustc version 1.99.0-nightly (87e5904f5 2026-07-20)"}
