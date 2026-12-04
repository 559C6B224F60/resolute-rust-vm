; ModuleID = 'reset.cfee3a24f23f8f42-cgu.0'
source_filename = "reset.cfee3a24f23f8f42-cgu.0"
target datalayout = "e-m:e-p270:32:32-p271:32:32-p272:64:64-i8:8:32-i16:16:32-i64:64-i128:128-n32:64-S128-Fn32"
target triple = "aarch64-unknown-none"

; Function Attrs: noredzone noreturn nounwind optsize uwtable
define dso_local void @reset() unnamed_addr #0 section ".reset" {
start:
  tail call void @resolute_init_stack(i32 noundef 28672) #2
  tail call void @firmware_main() #3
  unreachable
}

; Function Attrs: noredzone nounwind optsize uwtable
declare dso_local void @resolute_init_stack(i32 noundef) unnamed_addr #1

; Function Attrs: noredzone noreturn nounwind optsize uwtable
declare dso_local void @firmware_main() unnamed_addr #0

attributes #0 = { noredzone noreturn nounwind optsize uwtable "probe-stack"="inline-asm" "target-cpu"="generic" "target-features"="+v8a,+strict-align,-aes,-dotprod,-f32mm,-f64mm,-complxnum,-fp16fml,-fullfp16,-jsconv,-neon,-fp-armv8,-rdm,-sha2,-sha3,-sm4,-sme-fa64,-sve,-sve2,-sve2-aes,-sve2-bitperm,-sve2-sha3,-sve2-sm4,-sve2p1,-v8.1a,-v8.2a,-v8.3a,-v8.4a,-v8.5a,-v8.6a,-v8.7a,-v8.8a,-v8.9a,-v9.1a,-v9.2a,-v9.3a,-v9.4a,-v9.5a,-v9a" }
attributes #1 = { noredzone nounwind optsize uwtable "probe-stack"="inline-asm" "target-cpu"="generic" "target-features"="+v8a,+strict-align,-aes,-dotprod,-f32mm,-f64mm,-complxnum,-fp16fml,-fullfp16,-jsconv,-neon,-fp-armv8,-rdm,-sha2,-sha3,-sm4,-sme-fa64,-sve,-sve2,-sve2-aes,-sve2-bitperm,-sve2-sha3,-sve2-sm4,-sve2p1,-v8.1a,-v8.2a,-v8.3a,-v8.4a,-v8.5a,-v8.6a,-v8.7a,-v8.8a,-v8.9a,-v9.1a,-v9.2a,-v9.3a,-v9.4a,-v9.5a,-v9a" }
attributes #2 = { nounwind }
attributes #3 = { noreturn nounwind }

!llvm.module.flags = !{!0}
!llvm.ident = !{!1}

!0 = !{i32 7, !"uwtable", i32 2}
!1 = !{!"rustc version 1.99.0-nightly (87e5904f5 2026-07-20)"}
