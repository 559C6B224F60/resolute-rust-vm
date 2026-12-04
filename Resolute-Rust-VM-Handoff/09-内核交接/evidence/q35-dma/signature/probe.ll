; ModuleID = 'resolute_dma_probe.b07ed8b50eda5587-cgu.0'
source_filename = "resolute_dma_probe.b07ed8b50eda5587-cgu.0"
target datalayout = "e-m:e-p:32:32-p270:32:32-p271:32:32-p272:64:64-i128:128-f64:32:64-f80:32-n8:16:32-S128"
target triple = "i386-unknown-none"

; Function Attrs: noredzone noreturn nounwind optsize
define dso_local void @probe_dma() unnamed_addr #0 section ".dma" {
start:
  store volatile i32 0, ptr inttoptr (i32 102656 to ptr), align 256
  store volatile i32 167772160, ptr inttoptr (i32 102400 to ptr), align 4096
  store volatile i32 67108864, ptr inttoptr (i32 102404 to ptr), align 4
  store volatile i32 0, ptr inttoptr (i32 102408 to ptr), align 8
  store volatile i32 9502976, ptr inttoptr (i32 102412 to ptr), align 4
  fence syncscope("singlethread") seq_cst
  tail call void @resolute_fwcfg_dma_kick() #2
  br label %bb12

bb12:                                             ; preds = %bb19, %start
  %iter.sroa.0.0 = phi i32 [ 0, %start ], [ %1, %bb19 ]
  %exitcond.not = icmp eq i32 %iter.sroa.0.0, 100000
  br i1 %exitcond.not, label %bb22, label %bb15

bb15:                                             ; preds = %bb12
  %_0.i.i4 = load volatile i32, ptr inttoptr (i32 102400 to ptr), align 4096
  %0 = icmp eq i32 %_0.i.i4, 0
  br i1 %0, label %bb18, label %bb19

bb22:                                             ; preds = %bb12, %bb19
  fence syncscope("singlethread") seq_cst
  br label %bb31

bb18:                                             ; preds = %bb15
  fence syncscope("singlethread") seq_cst
  %_0.i.i5 = load volatile i32, ptr inttoptr (i32 102656 to ptr), align 256
  %_22 = icmp eq i32 %_0.i.i5, 1431127377
  br i1 %_22, label %bb28, label %bb31

bb19:                                             ; preds = %bb15
  %1 = add nuw nsw i32 %iter.sroa.0.0, 1
  %2 = and i32 %_0.i.i4, 16777216
  %3 = icmp eq i32 %2, 0
  br i1 %3, label %bb12, label %bb22

bb31:                                             ; preds = %bb22, %bb18
  store volatile i8 69, ptr inttoptr (i32 1292 to ptr), align 4
  tail call void @resolute_dma_failure() #2
  br label %bb34.preheader

bb28:                                             ; preds = %bb18
  store volatile i8 68, ptr inttoptr (i32 1292 to ptr), align 4
  tail call void @resolute_dma_success() #2
  br label %bb34.preheader

bb34.preheader:                                   ; preds = %bb28, %bb31
  br label %bb34

bb34:                                             ; preds = %bb34.preheader, %bb34
  tail call void @resolute_dma_idle() #2
  br label %bb34
}

; Function Attrs: noredzone nounwind optsize
declare dso_local void @resolute_fwcfg_dma_kick() unnamed_addr #1

; Function Attrs: noredzone nounwind optsize
declare dso_local void @resolute_dma_failure() unnamed_addr #1

; Function Attrs: noredzone nounwind optsize
declare dso_local void @resolute_dma_success() unnamed_addr #1

; Function Attrs: noredzone nounwind optsize
declare dso_local void @resolute_dma_idle() unnamed_addr #1

attributes #0 = { noredzone noreturn nounwind optsize "target-cpu"="i386" "target-features"="-aes,-avx,-avx10.1,-avx10.2,-avx2,-avx512bf16,-avx512bitalg,-avx512bw,-avx512cd,-avx512dq,-avx512f,-avx512fp16,-avx512ifma,-avx512vbmi,-avx512vbmi2,-avx512vl,-avx512vnni,-avx512vp2intersect,-avx512vpopcntdq,-avxifma,-avxneconvert,-avxvnni,-avxvnniint16,-avxvnniint8,-f16c,-fma,-fma4,-gfni,-kl,-pclmul,-sha,-sha512,-sm3,-sm4,-sse,-sse2,-sse3,-sse4.1,-sse4.2,-sse4a,-ssse3,-vaes,-vpclmulqdq,-widekl,-xop,-aes,-avx,-avx10.1,-avx10.2,-avx2,-avx512bf16,-avx512bitalg,-avx512bw,-avx512cd,-avx512dq,-avx512f,-avx512fp16,-avx512ifma,-avx512vbmi,-avx512vbmi2,-avx512vl,-avx512vnni,-avx512vp2intersect,-avx512vpopcntdq,-avxifma,-avxneconvert,-avxvnni,-avxvnniint16,-avxvnniint8,-f16c,-fma,-fma4,-gfni,-kl,-pclmul,-sha,-sha512,-sm3,-sm4,-sse2,-sse3,-sse4.1,-sse4.2,-sse4a,-ssse3,-vaes,-vpclmulqdq,-widekl,-xop,+soft-float" }
attributes #1 = { noredzone nounwind optsize "target-cpu"="i386" "target-features"="-aes,-avx,-avx10.1,-avx10.2,-avx2,-avx512bf16,-avx512bitalg,-avx512bw,-avx512cd,-avx512dq,-avx512f,-avx512fp16,-avx512ifma,-avx512vbmi,-avx512vbmi2,-avx512vl,-avx512vnni,-avx512vp2intersect,-avx512vpopcntdq,-avxifma,-avxneconvert,-avxvnni,-avxvnniint16,-avxvnniint8,-f16c,-fma,-fma4,-gfni,-kl,-pclmul,-sha,-sha512,-sm3,-sm4,-sse,-sse2,-sse3,-sse4.1,-sse4.2,-sse4a,-ssse3,-vaes,-vpclmulqdq,-widekl,-xop,-aes,-avx,-avx10.1,-avx10.2,-avx2,-avx512bf16,-avx512bitalg,-avx512bw,-avx512cd,-avx512dq,-avx512f,-avx512fp16,-avx512ifma,-avx512vbmi,-avx512vbmi2,-avx512vl,-avx512vnni,-avx512vp2intersect,-avx512vpopcntdq,-avxifma,-avxneconvert,-avxvnni,-avxvnniint16,-avxvnniint8,-f16c,-fma,-fma4,-gfni,-kl,-pclmul,-sha,-sha512,-sm3,-sm4,-sse2,-sse3,-sse4.1,-sse4.2,-sse4a,-ssse3,-vaes,-vpclmulqdq,-widekl,-xop,+soft-float" }
attributes #2 = { nounwind }

!llvm.ident = !{!0}

!0 = !{!"rustc version 1.99.0-nightly (87e5904f5 2026-07-20)"}
