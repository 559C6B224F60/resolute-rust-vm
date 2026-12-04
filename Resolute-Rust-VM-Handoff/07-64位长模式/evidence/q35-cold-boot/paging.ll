; ModuleID = 'resolute_rom_paging.198473e59294d173-cgu.0'
source_filename = "resolute_rom_paging.198473e59294d173-cgu.0"
target datalayout = "e-m:e-p:32:32-p270:32:32-p271:32:32-p272:64:64-i128:128-f64:32:64-f80:32-n8:16:32-S128"
target triple = "i386-unknown-none"

; Function Attrs: noredzone noreturn nounwind optsize
define dso_local void @prepare_tables() unnamed_addr #0 section ".paging" {
start:
  store volatile i8 80, ptr inttoptr (i32 1284 to ptr), align 4
  store volatile i64 0, ptr inttoptr (i32 1664 to ptr), align 128
  store volatile i64 58434644969848831, ptr inttoptr (i32 1672 to ptr), align 8
  store volatile i64 58425848876826623, ptr inttoptr (i32 1680 to ptr), align 16
  store volatile i64 9176524045418496, ptr inttoptr (i32 1688 to ptr), align 8
  store volatile i16 31, ptr inttoptr (i32 1696 to ptr), align 32
  store volatile i16 1664, ptr inttoptr (i32 1698 to ptr), align 2
  store volatile i16 0, ptr inttoptr (i32 1700 to ptr), align 4
  br label %bb5.i

bb5.i:                                            ; preds = %start, %bb5.i
  %iter.i.sroa.0.022 = phi i32 [ 0, %start ], [ %_0.i.i.i.i, %bb5.i ]
  %_0.i.i.i.i = add nuw nsw i32 %iter.i.sroa.0.022, 1
  %offset.i = shl nuw nsw i32 %iter.i.sroa.0.022, 3
  %_9.i = or disjoint i32 %offset.i, 65536
  %_0.i15.i = inttoptr i32 %_9.i to ptr
  store volatile i64 0, ptr %_0.i15.i, align 8
  %_11.i = or disjoint i32 %offset.i, 69632
  %_0.i16.i = inttoptr i32 %_11.i to ptr
  store volatile i64 0, ptr %_0.i16.i, align 8
  %_13.i = or disjoint i32 %offset.i, 73728
  %_0.i17.i = inttoptr i32 %_13.i to ptr
  store volatile i64 0, ptr %_0.i17.i, align 8
  %_15.i = or disjoint i32 %offset.i, 77824
  %_0.i18.i = inttoptr i32 %_15.i to ptr
  store volatile i64 0, ptr %_0.i18.i, align 8
  %_17.i = or disjoint i32 %offset.i, 81920
  %_0.i19.i = inttoptr i32 %_17.i to ptr
  store volatile i64 0, ptr %_0.i19.i, align 8
  %exitcond.not = icmp eq i32 %_0.i.i.i.i, 512
  br i1 %exitcond.not, label %bb6.i, label %bb5.i

bb6.i:                                            ; preds = %bb5.i
  store volatile i64 69635, ptr inttoptr (i32 65536 to ptr), align 65536
  store volatile i64 73731, ptr inttoptr (i32 69632 to ptr), align 4096
  store volatile i64 77827, ptr inttoptr (i32 69656 to ptr), align 8
  store volatile i64 131, ptr inttoptr (i32 73728 to ptr), align 8192
  store volatile i64 81923, ptr inttoptr (i32 81912 to ptr), align 8
  br label %bb24.i

bb24.i:                                           ; preds = %bb6.i, %bb24.i
  %iter1.i.sroa.0.023 = phi i32 [ 0, %bb6.i ], [ %_0.i.i.i.i14, %bb24.i ]
  %_0.i.i.i.i14 = add nuw nsw i32 %iter1.i.sroa.0.023, 1
  %_38.i = shl nuw nsw i32 %iter1.i.sroa.0.023, 12
  %_42.i = shl nuw nsw i32 %iter1.i.sroa.0.023, 3
  %_40.i = add nuw nsw i32 %_42.i, 85888
  %0 = add nuw nsw i32 %_38.i, -65535
  %_43.i = zext i32 %0 to i64
  %_0.i.i = inttoptr i32 %_40.i to ptr
  store volatile i64 %_43.i, ptr %_0.i.i, align 8
  %exitcond24.not = icmp eq i32 %_0.i.i.i.i14, 16
  br i1 %exitcond24.not, label %_RNvCs2bPmHxsFHMd_19resolute_rom_paging12build_tables.exit, label %bb24.i

_RNvCs2bPmHxsFHMd_19resolute_rom_paging12build_tables.exit: ; preds = %bb24.i
  tail call void @resolute_paging_ready(i32 noundef -49408) #1
  unreachable
}

; Function Attrs: noredzone noreturn nounwind optsize
declare dso_local void @resolute_paging_ready(i32 noundef) unnamed_addr #0

attributes #0 = { noredzone noreturn nounwind optsize "target-cpu"="i386" "target-features"="-aes,-avx,-avx10.1,-avx10.2,-avx2,-avx512bf16,-avx512bitalg,-avx512bw,-avx512cd,-avx512dq,-avx512f,-avx512fp16,-avx512ifma,-avx512vbmi,-avx512vbmi2,-avx512vl,-avx512vnni,-avx512vp2intersect,-avx512vpopcntdq,-avxifma,-avxneconvert,-avxvnni,-avxvnniint16,-avxvnniint8,-f16c,-fma,-fma4,-gfni,-kl,-pclmul,-sha,-sha512,-sm3,-sm4,-sse,-sse2,-sse3,-sse4.1,-sse4.2,-sse4a,-ssse3,-vaes,-vpclmulqdq,-widekl,-xop,-aes,-avx,-avx10.1,-avx10.2,-avx2,-avx512bf16,-avx512bitalg,-avx512bw,-avx512cd,-avx512dq,-avx512f,-avx512fp16,-avx512ifma,-avx512vbmi,-avx512vbmi2,-avx512vl,-avx512vnni,-avx512vp2intersect,-avx512vpopcntdq,-avxifma,-avxneconvert,-avxvnni,-avxvnniint16,-avxvnniint8,-f16c,-fma,-fma4,-gfni,-kl,-pclmul,-sha,-sha512,-sm3,-sm4,-sse2,-sse3,-sse4.1,-sse4.2,-sse4a,-ssse3,-vaes,-vpclmulqdq,-widekl,-xop,+soft-float" }
attributes #1 = { noreturn nounwind }

!llvm.ident = !{!0}

!0 = !{!"rustc version 1.99.0-nightly (87e5904f5 2026-07-20)"}
