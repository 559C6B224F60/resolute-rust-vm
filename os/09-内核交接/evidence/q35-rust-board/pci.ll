; ModuleID = 'resolute_loader_abi.7ab77edb164d24a8-cgu.0'
source_filename = "resolute_loader_abi.7ab77edb164d24a8-cgu.0"
target datalayout = "e-m:e-p:32:32-p270:32:32-p271:32:32-p272:64:64-i128:128-f64:32:64-f80:32-n8:16:32-S128"
target triple = "i386-unknown-none"

; Function Attrs: noredzone nounwind optsize
define dso_local void @pci_access() unnamed_addr #0 {
start:
  %_0.i.i = load volatile i32, ptr inttoptr (i32 102936 to ptr), align 8
  %0 = icmp eq i32 %_0.i.i, 0
  br i1 %0, label %bb3, label %bb4

bb3:                                              ; preds = %start
  tail call void @resolute_pci_read() #1
  br label %bb5

bb4:                                              ; preds = %start
  tail call void @resolute_pci_write() #1
  br label %bb5

bb5:                                              ; preds = %bb4, %bb3
  fence syncscope("singlethread") seq_cst
  ret void
}

; Function Attrs: noredzone nounwind optsize
declare dso_local void @resolute_pci_read() unnamed_addr #0

; Function Attrs: noredzone nounwind optsize
declare dso_local void @resolute_pci_write() unnamed_addr #0

attributes #0 = { noredzone nounwind optsize "target-cpu"="i386" "target-features"="-aes,-avx,-avx10.1,-avx10.2,-avx2,-avx512bf16,-avx512bitalg,-avx512bw,-avx512cd,-avx512dq,-avx512f,-avx512fp16,-avx512ifma,-avx512vbmi,-avx512vbmi2,-avx512vl,-avx512vnni,-avx512vp2intersect,-avx512vpopcntdq,-avxifma,-avxneconvert,-avxvnni,-avxvnniint16,-avxvnniint8,-f16c,-fma,-fma4,-gfni,-kl,-pclmul,-sha,-sha512,-sm3,-sm4,-sse,-sse2,-sse3,-sse4.1,-sse4.2,-sse4a,-ssse3,-vaes,-vpclmulqdq,-widekl,-xop,-aes,-avx,-avx10.1,-avx10.2,-avx2,-avx512bf16,-avx512bitalg,-avx512bw,-avx512cd,-avx512dq,-avx512f,-avx512fp16,-avx512ifma,-avx512vbmi,-avx512vbmi2,-avx512vl,-avx512vnni,-avx512vp2intersect,-avx512vpopcntdq,-avxifma,-avxneconvert,-avxvnni,-avxvnniint16,-avxvnniint8,-f16c,-fma,-fma4,-gfni,-kl,-pclmul,-sha,-sha512,-sm3,-sm4,-sse2,-sse3,-sse4.1,-sse4.2,-sse4a,-ssse3,-vaes,-vpclmulqdq,-widekl,-xop,+soft-float" }
attributes #1 = { nounwind }

!llvm.ident = !{!0}

!0 = !{!"rustc version 1.99.0-nightly (87e5904f5 2026-07-20)"}
