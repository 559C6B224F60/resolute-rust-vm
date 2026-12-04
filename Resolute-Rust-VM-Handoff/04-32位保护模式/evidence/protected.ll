; ModuleID = 'resolute_rom_protected.85df17b5657868ed-cgu.0'
source_filename = "resolute_rom_protected.85df17b5657868ed-cgu.0"
target datalayout = "e-m:e-p:32:32-p270:32:32-p271:32:32-p272:64:64-i128:128-f64:32:64-f80:32-n8:16:32-S128"
target triple = "i386-unknown-none"

; Function Attrs: noredzone noreturn nounwind optsize
define dso_local void @protected_main() unnamed_addr #0 section ".protected" {
start:
  tail call void @resolute_set_pm_data_and_stack(i16 noundef zeroext 16, i32 noundef 30720) #1
  store volatile i8 80, ptr inttoptr (i32 1284 to ptr), align 4
  tail call void @resolute_port_out_u8(i16 noundef zeroext 1016, i8 noundef zeroext 80) #1
  br label %bb4

bb4:                                              ; preds = %bb4, %start
  tail call void @llvm.x86.sse2.pause()
  br label %bb4
}

; Function Attrs: nounwind
declare void @llvm.x86.sse2.pause() #1

; Function Attrs: noredzone nounwind optsize
declare dso_local void @resolute_set_pm_data_and_stack(i16 noundef zeroext, i32 noundef) unnamed_addr #2

; Function Attrs: noredzone nounwind optsize
declare dso_local void @resolute_port_out_u8(i16 noundef zeroext, i8 noundef zeroext) unnamed_addr #2

attributes #0 = { noredzone noreturn nounwind optsize "target-cpu"="i386" "target-features"="-aes,-avx,-avx10.1,-avx10.2,-avx2,-avx512bf16,-avx512bitalg,-avx512bw,-avx512cd,-avx512dq,-avx512f,-avx512fp16,-avx512ifma,-avx512vbmi,-avx512vbmi2,-avx512vl,-avx512vnni,-avx512vp2intersect,-avx512vpopcntdq,-avxifma,-avxneconvert,-avxvnni,-avxvnniint16,-avxvnniint8,-f16c,-fma,-fma4,-gfni,-kl,-pclmul,-sha,-sha512,-sm3,-sm4,-sse,-sse2,-sse3,-sse4.1,-sse4.2,-sse4a,-ssse3,-vaes,-vpclmulqdq,-widekl,-xop,-aes,-avx,-avx10.1,-avx10.2,-avx2,-avx512bf16,-avx512bitalg,-avx512bw,-avx512cd,-avx512dq,-avx512f,-avx512fp16,-avx512ifma,-avx512vbmi,-avx512vbmi2,-avx512vl,-avx512vnni,-avx512vp2intersect,-avx512vpopcntdq,-avxifma,-avxneconvert,-avxvnni,-avxvnniint16,-avxvnniint8,-f16c,-fma,-fma4,-gfni,-kl,-pclmul,-sha,-sha512,-sm3,-sm4,-sse2,-sse3,-sse4.1,-sse4.2,-sse4a,-ssse3,-vaes,-vpclmulqdq,-widekl,-xop,+soft-float" }
attributes #1 = { nounwind }
attributes #2 = { noredzone nounwind optsize "target-cpu"="i386" "target-features"="-aes,-avx,-avx10.1,-avx10.2,-avx2,-avx512bf16,-avx512bitalg,-avx512bw,-avx512cd,-avx512dq,-avx512f,-avx512fp16,-avx512ifma,-avx512vbmi,-avx512vbmi2,-avx512vl,-avx512vnni,-avx512vp2intersect,-avx512vpopcntdq,-avxifma,-avxneconvert,-avxvnni,-avxvnniint16,-avxvnniint8,-f16c,-fma,-fma4,-gfni,-kl,-pclmul,-sha,-sha512,-sm3,-sm4,-sse,-sse2,-sse3,-sse4.1,-sse4.2,-sse4a,-ssse3,-vaes,-vpclmulqdq,-widekl,-xop,-aes,-avx,-avx10.1,-avx10.2,-avx2,-avx512bf16,-avx512bitalg,-avx512bw,-avx512cd,-avx512dq,-avx512f,-avx512fp16,-avx512ifma,-avx512vbmi,-avx512vbmi2,-avx512vl,-avx512vnni,-avx512vp2intersect,-avx512vpopcntdq,-avxifma,-avxneconvert,-avxvnni,-avxvnniint16,-avxvnniint8,-f16c,-fma,-fma4,-gfni,-kl,-pclmul,-sha,-sha512,-sm3,-sm4,-sse2,-sse3,-sse4.1,-sse4.2,-sse4a,-ssse3,-vaes,-vpclmulqdq,-widekl,-xop,+soft-float" }

!llvm.ident = !{!0}

!0 = !{!"rustc version 1.99.0-nightly (87e5904f5 2026-07-20)"}
