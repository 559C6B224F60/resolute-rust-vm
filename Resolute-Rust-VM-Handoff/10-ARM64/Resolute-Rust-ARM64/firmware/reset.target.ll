declare void @llvm.write_register.i64(metadata, i64)
define void @reset() noreturn nounwind {
  call void @llvm.write_register.i64(metadata !0, i64 1077936128)
  musttail call void inttoptr (i64 4096 to ptr)() nounwind
  ret void
}
!0 = !{!"sp"}
