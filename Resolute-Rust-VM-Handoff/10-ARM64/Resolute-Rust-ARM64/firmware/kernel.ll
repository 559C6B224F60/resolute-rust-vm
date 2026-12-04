; ModuleID = 'kernel.52cd52fa05fa4ce5-cgu.0'
source_filename = "kernel.52cd52fa05fa4ce5-cgu.0"
target datalayout = "e-m:e-p270:32:32-p271:32:32-p272:64:64-i8:8:32-i16:16:32-i64:64-i128:128-n32:64-S128-Fn32"
target triple = "aarch64-unknown-none"

; kernel::print_bytes
; Function Attrs: nofree norecurse noredzone nounwind optsize memory(readwrite, target_mem0: none, target_mem1: none) uwtable
define internal fastcc void @_RNvCs76KHTDODLsn_6kernel11print_bytes(i32 noundef range(i32 1077940225, 1077940224) %address, i32 noundef %size) unnamed_addr #0 {
start:
  %_44.not = icmp eq i32 %size, 0
  br i1 %_44.not, label %bb5, label %bb2.preheader

bb2.preheader:                                    ; preds = %start
  %wide.trip.count = zext i32 %size to i64
  br label %bb2

bb5:                                              ; preds = %_RNvCs76KHTDODLsn_6kernel8put_byte.exit, %start
  %_0.i24.i = load volatile i8, ptr inttoptr (i64 65808 to ptr), align 16
  %0 = icmp eq i8 %_0.i24.i, 0
  br i1 %0, label %_RNvCs76KHTDODLsn_6kernel3say.exit, label %bb1.i.preheader.i

bb1.i.preheader.i:                                ; preds = %bb5, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i
  %_0.i7.in.i = phi i8 [ %_0.i2.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i ], [ %_0.i24.i, %bb5 ]
  %address.sroa.0.06.i = phi i32 [ %2, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i ], [ 65808, %bb5 ]
  br label %bb1.i.i

bb1.i.i:                                          ; preds = %bb1.i.i, %bb1.i.preheader.i
  %_0.i1.i.i = load volatile i32, ptr inttoptr (i64 150994968 to ptr), align 8
  %_2.i.i = and i32 %_0.i1.i.i, 32
  %1 = icmp eq i32 %_2.i.i, 0
  br i1 %1, label %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i, label %bb1.i.i

_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i:        ; preds = %bb1.i.i
  %_0.i7.i = zext i8 %_0.i7.in.i to i32
  store volatile i32 %_0.i7.i, ptr inttoptr (i64 150994944 to ptr), align 16777216
  %2 = add i32 %address.sroa.0.06.i, 1
  %3 = zext i32 %2 to i64
  %_3.i.i = inttoptr i64 %3 to ptr
  %_0.i2.i = load volatile i8, ptr %_3.i.i, align 1
  %4 = icmp eq i8 %_0.i2.i, 0
  br i1 %4, label %_RNvCs76KHTDODLsn_6kernel3say.exit, label %bb1.i.preheader.i

_RNvCs76KHTDODLsn_6kernel3say.exit:               ; preds = %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i, %bb5
  ret void

bb2:                                              ; preds = %bb2.preheader, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit
  %indvars.iv = phi i64 [ 0, %bb2.preheader ], [ %indvars.iv.next, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit ]
  %5 = trunc nuw i64 %indvars.iv to i32
  %_8 = add i32 %address, %5
  %6 = zext i32 %_8 to i64
  %_3.i = inttoptr i64 %6 to ptr
  %_0.i3 = load volatile i8, ptr %_3.i, align 1
  br label %bb1.i

bb1.i:                                            ; preds = %bb1.i, %bb2
  %_0.i1.i = load volatile i32, ptr inttoptr (i64 150994968 to ptr), align 8
  %_2.i = and i32 %_0.i1.i, 32
  %7 = icmp eq i32 %_2.i, 0
  br i1 %7, label %_RNvCs76KHTDODLsn_6kernel8put_byte.exit, label %bb1.i

_RNvCs76KHTDODLsn_6kernel8put_byte.exit:          ; preds = %bb1.i
  %_0.i = zext i8 %_0.i3 to i32
  store volatile i32 %_0.i, ptr inttoptr (i64 150994944 to ptr), align 16777216
  %indvars.iv.next = add nuw nsw i64 %indvars.iv, 1
  %exitcond.not = icmp eq i64 %indvars.iv.next, %wide.trip.count
  br i1 %exitcond.not, label %bb5, label %bb2
}

; kernel::scan_directory
; Function Attrs: nofree norecurse noredzone nounwind optsize memory(readwrite, target_mem0: none, target_mem1: none) uwtable
define internal fastcc noundef i32 @_RNvCs76KHTDODLsn_6kernel14scan_directory(i32 noundef %path_len, i1 noundef zeroext %listing) unnamed_addr #0 {
start:
  %_3 = icmp ne i32 %path_len, 0
  %brmerge = or i1 %_3, %listing
  br i1 %brmerge, label %bb4.preheader, label %bb53

bb4.preheader:                                    ; preds = %start
  %_59.i = icmp eq i32 %path_len, 0
  %wide.trip.count.i = zext i32 %path_len to i64
  %0 = add nuw i32 %path_len, 1
  br label %bb5

bb53:                                             ; preds = %bb22.i, %bb1.i, %bb16.i, %_RNvCs76KHTDODLsn_6kernel11next_header.exit, %bb5, %bb49, %bb20, %bb2.i.i, %start
  %header.sroa.0.0 = phi i32 [ -1, %bb2.i.i ], [ 1, %start ], [ -1, %bb1.i ], [ -1, %bb16.i ], [ -1, %bb22.i ], [ -1, %_RNvCs76KHTDODLsn_6kernel11next_header.exit ], [ %header.sroa.0.178, %bb20 ], [ 0, %bb5 ], [ -1, %bb49 ]
  ret i32 %header.sroa.0.0

bb5:                                              ; preds = %bb4.preheader, %bb49
  %header.sroa.0.178 = phi i32 [ 66560, %bb4.preheader ], [ %12, %bb49 ]
  %1 = zext i32 %header.sroa.0.178 to i64
  %_3.i28 = inttoptr i64 %1 to ptr
  %_0.i31 = load volatile i8, ptr %_3.i28, align 1
  %2 = icmp eq i8 %_0.i31, 0
  br i1 %2, label %bb53, label %bb1.i

bb1.i:                                            ; preds = %bb5
  %_6.i = add i32 %header.sroa.0.178, 345
  %3 = zext i32 %_6.i to i64
  %_3.i2.i = inttoptr i64 %3 to ptr
  %_0.i5.i = load volatile i8, ptr %_3.i2.i, align 1
  %4 = icmp eq i8 %_0.i5.i, 0
  br i1 %4, label %bb5.i, label %bb53

bb5.i:                                            ; preds = %bb1.i
  %_8.i = add i32 %header.sroa.0.178, 257
  br label %bb2.i.i

bb1.i.i:                                          ; preds = %bb2.i.i
  %indvars.iv.next.i.i = add nuw nsw i64 %indvars.iv.i.i, 1
  %exitcond.not.i.i = icmp eq i64 %indvars.iv.next.i.i, 6
  br i1 %exitcond.not.i.i, label %bb10.i, label %bb2.i.i

bb2.i.i:                                          ; preds = %bb1.i.i, %bb5.i
  %indvars.iv.i.i = phi i64 [ 0, %bb5.i ], [ %indvars.iv.next.i.i, %bb1.i.i ]
  %5 = trunc nuw i64 %indvars.iv.i.i to i32
  %_9.i.i = add i32 %_8.i, %5
  %6 = zext i32 %_9.i.i to i64
  %_3.i4.i.i = inttoptr i64 %6 to ptr
  %_0.i7.i.i = load volatile i8, ptr %_3.i4.i.i, align 1
  %_12.i.i = add nuw nsw i64 %indvars.iv.i.i, 66039
  %7 = and i64 %_12.i.i, 4294967295
  %_3.i.i.i = inttoptr i64 %7 to ptr
  %_0.i8.i.i = load volatile i8, ptr %_3.i.i.i, align 1
  %_7.not.i.i = icmp eq i8 %_0.i7.i.i, %_0.i8.i.i
  br i1 %_7.not.i.i, label %bb1.i.i, label %bb53

bb16.i:                                           ; preds = %bb15.i
  %_19.i = add i32 %header.sroa.0.178, 124
; call kernel::octal
  %size.i = tail call fastcc noundef i32 @_RNvCs76KHTDODLsn_6kernel5octal(i32 noundef %_19.i, i32 noundef 12) #6
  %remaining.i = sub i32 76288, %header.sroa.0.178
  %_23.i = add i32 %header.sroa.0.178, 148
; call kernel::octal
  %_22.i = tail call fastcc noundef i32 @_RNvCs76KHTDODLsn_6kernel5octal(i32 noundef %_23.i, i32 noundef 8) #6
  %_21.i = icmp ne i32 %11, %_22.i
  %_24.i = icmp ugt i32 %size.i, %remaining.i
  %or.cond.i = or i1 %_24.i, %_21.i
  br i1 %or.cond.i, label %bb53, label %bb22.i

bb10.i:                                           ; preds = %bb1.i.i, %bb15.i
  %indvars.iv.i = phi i64 [ %indvars.iv.next.i, %bb15.i ], [ 0, %bb1.i.i ]
  %sum.sroa.0.09.i = phi i32 [ %11, %bb15.i ], [ 0, %bb1.i.i ]
  %8 = trunc i64 %indvars.iv.i to i32
  %9 = add i32 %8, -148
  %spec.select.i.i.i = icmp ult i32 %9, 8
  br i1 %spec.select.i.i.i, label %bb15.i, label %bb13.i

bb22.i:                                           ; preds = %bb16.i
  %_26.i = add i32 %size.i, 511
  %padded.i = and i32 %_26.i, -512
  %_27.i = icmp ugt i32 %padded.i, %remaining.i
  br i1 %_27.i, label %bb53, label %_RNvCs76KHTDODLsn_6kernel11next_header.exit

bb13.i:                                           ; preds = %bb10.i
  %_16.i = add i32 %header.sroa.0.178, %8
  %10 = zext i32 %_16.i to i64
  %_3.i.i = inttoptr i64 %10 to ptr
  %_0.i6.i = load volatile i8, ptr %_3.i.i, align 1
  %_0.i.i = zext i8 %_0.i6.i to i32
  br label %bb15.i

bb15.i:                                           ; preds = %bb13.i, %bb10.i
  %_13.sroa.0.0.i = phi i32 [ %_0.i.i, %bb13.i ], [ 32, %bb10.i ]
  %11 = add i32 %_13.sroa.0.0.i, %sum.sroa.0.09.i
  %indvars.iv.next.i = add nuw nsw i64 %indvars.iv.i, 1
  %exitcond.not.i = icmp eq i64 %indvars.iv.next.i, 512
  br i1 %exitcond.not.i, label %bb16.i, label %bb10.i

_RNvCs76KHTDODLsn_6kernel11next_header.exit:      ; preds = %bb22.i
  %_28.i = add i32 %header.sroa.0.178, 512
  %12 = add i32 %_28.i, %padded.i
  %13 = icmp eq i32 %12, -1
  br i1 %13, label %bb53, label %bb2.i

bb2.i:                                            ; preds = %_RNvCs76KHTDODLsn_6kernel11next_header.exit, %bb4.i
  %indvars.iv.i33 = phi i64 [ %indvars.iv.next.i34, %bb4.i ], [ 0, %_RNvCs76KHTDODLsn_6kernel11next_header.exit ]
  %14 = trunc nuw nsw i64 %indvars.iv.i33 to i32
  %_5.i = add i32 %header.sroa.0.178, %14
  %15 = zext i32 %_5.i to i64
  %_3.i7.i = inttoptr i64 %15 to ptr
  %_0.i10.i = load volatile i8, ptr %_3.i7.i, align 1
  %16 = icmp eq i8 %_0.i10.i, 0
  br i1 %16, label %bb7.i, label %bb4.i

bb7.i:                                            ; preds = %bb2.i
  %17 = icmp eq i64 %indvars.iv.i33, 0
  br i1 %17, label %_RNvCs76KHTDODLsn_6kernel18member_name_length.exit.thread, label %_RNvCs76KHTDODLsn_6kernel18member_name_length.exit

_RNvCs76KHTDODLsn_6kernel18member_name_length.exit.thread: ; preds = %bb7.i
  %_1462 = add i32 %header.sroa.0.178, 156
  %18 = zext i32 %_1462 to i64
  %_3.i2563 = inttoptr i64 %18 to ptr
  %_0.i3864 = load volatile i8, ptr %_3.i2563, align 1
  br label %bb49

bb4.i:                                            ; preds = %bb2.i
  %indvars.iv.next.i34 = add nuw nsw i64 %indvars.iv.i33, 1
  %exitcond.not.i35 = icmp eq i64 %indvars.iv.next.i34, 100
  br i1 %exitcond.not.i35, label %_RNvCs76KHTDODLsn_6kernel18member_name_length.exit, label %bb2.i

_RNvCs76KHTDODLsn_6kernel18member_name_length.exit: ; preds = %bb4.i, %bb7.i
  %n.sroa.0.013.i = phi i32 [ %14, %bb7.i ], [ 100, %bb4.i ]
  %_10.i = add i32 %header.sroa.0.178, -1
  %_9.i = add i32 %_10.i, %n.sroa.0.013.i
  %19 = zext i32 %_9.i to i64
  %_3.i.i36 = inttoptr i64 %19 to ptr
  %_0.i11.i = load volatile i8, ptr %_3.i.i36, align 1
  %20 = icmp eq i8 %_0.i11.i, 47
  %21 = sext i1 %20 to i32
  %spec.select.i = add nsw i32 %n.sroa.0.013.i, %21
  %_14 = add i32 %header.sroa.0.178, 156
  %22 = zext i32 %_14 to i64
  %_3.i25 = inttoptr i64 %22 to ptr
  %_0.i38 = load volatile i8, ptr %_3.i25, align 1
  %_16.not = icmp eq i32 %spec.select.i, 0
  br i1 %_16.not, label %bb49, label %bb14

bb49:                                             ; preds = %bb2.i39, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i, %bb20, %bb44, %_RNvCs76KHTDODLsn_6kernel18member_name_length.exit.thread, %bb35, %bb25, %bb22, %bb16, %bb15, %_RNvCs76KHTDODLsn_6kernel18member_name_length.exit
  %notsub = add i32 %12, -76801
  %_4 = icmp ult i32 %notsub, -512
  br i1 %_4, label %bb5, label %bb53

bb14:                                             ; preds = %_RNvCs76KHTDODLsn_6kernel18member_name_length.exit
  %23 = icmp eq i8 %_0.i38, 48
  br i1 %23, label %bb16, label %bb15

bb16:                                             ; preds = %bb14
  %_17.old.not = icmp ult i32 %spec.select.i, %path_len
  br i1 %_17.old.not, label %bb49, label %bb17

bb15:                                             ; preds = %bb14
  %24 = icmp eq i8 %_0.i38, 53
  %_17 = icmp uge i32 %spec.select.i, %path_len
  %or.cond = and i1 %24, %_17
  br i1 %or.cond, label %bb17, label %bb49

bb17:                                             ; preds = %bb15, %bb16
  br i1 %_59.i, label %bb19, label %bb2.i39

bb1.i44:                                          ; preds = %bb2.i39
  %indvars.iv.next.i45 = add nuw nsw i64 %indvars.iv.i40, 1
  %exitcond.not.i46 = icmp eq i64 %indvars.iv.next.i45, %wide.trip.count.i
  br i1 %exitcond.not.i46, label %bb19, label %bb2.i39

bb2.i39:                                          ; preds = %bb17, %bb1.i44
  %indvars.iv.i40 = phi i64 [ %indvars.iv.next.i45, %bb1.i44 ], [ 0, %bb17 ]
  %25 = trunc nuw i64 %indvars.iv.i40 to i32
  %_9.i41 = add i32 %header.sroa.0.178, %25
  %26 = zext i32 %_9.i41 to i64
  %_3.i4.i = inttoptr i64 %26 to ptr
  %_0.i7.i = load volatile i8, ptr %_3.i4.i, align 1
  %_12.i = add nuw nsw i64 %indvars.iv.i40, 1077942528
  %27 = and i64 %_12.i, 4294967295
  %_3.i.i42 = inttoptr i64 %27 to ptr
  %_0.i8.i = load volatile i8, ptr %_3.i.i42, align 1
  %_7.not.i = icmp eq i8 %_0.i7.i, %_0.i8.i
  br i1 %_7.not.i, label %bb1.i44, label %bb49

bb19:                                             ; preds = %bb1.i44, %bb17
  %_20 = icmp eq i32 %spec.select.i, %path_len
  br i1 %_20, label %bb20, label %bb22

bb22:                                             ; preds = %bb19
  %_21 = icmp ugt i32 %spec.select.i, %path_len
  %or.cond2 = and i1 %listing, %_21
  br i1 %or.cond2, label %bb24, label %bb49

bb20:                                             ; preds = %bb19
  br i1 %listing, label %bb49, label %bb53

bb24:                                             ; preds = %bb22
  br i1 %_3, label %bb25, label %bb28

bb25:                                             ; preds = %bb24
  %_23 = add i32 %header.sroa.0.178, %path_len
  %28 = zext i32 %_23 to i64
  %_3.i22 = inttoptr i64 %28 to ptr
  %_0.i47 = load volatile i8, ptr %_3.i22, align 1
  %29 = icmp eq i8 %_0.i47, 47
  br i1 %29, label %bb28, label %bb49

bb28:                                             ; preds = %bb25, %bb24
  %start1.sroa.0.0 = phi i32 [ 0, %bb24 ], [ %0, %bb25 ]
  %_2773 = icmp ult i32 %start1.sroa.0.0, %spec.select.i
  br i1 %_2773, label %bb30.preheader, label %bb35

bb30.preheader:                                   ; preds = %bb28
  %30 = zext i32 %start1.sroa.0.0 to i64
  br label %bb30

bb30:                                             ; preds = %bb30.preheader, %bb32
  %indvars.iv = phi i64 [ %30, %bb30.preheader ], [ %indvars.iv.next, %bb32 ]
  %31 = trunc nuw i64 %indvars.iv to i32
  %_30 = add i32 %header.sroa.0.178, %31
  %32 = zext i32 %_30 to i64
  %_3.i19 = inttoptr i64 %32 to ptr
  %_0.i48 = load volatile i8, ptr %_3.i19, align 1
  %33 = icmp eq i8 %_0.i48, 47
  br i1 %33, label %bb35, label %bb32

bb35:                                             ; preds = %bb30, %bb28
  %i.sroa.0.0.lcssa = phi i32 [ %start1.sroa.0.0, %bb28 ], [ %31, %bb30 ]
  %_33 = icmp eq i32 %i.sroa.0.0.lcssa, %spec.select.i
  br i1 %_33, label %bb38.preheader, label %bb49

bb38.preheader:                                   ; preds = %bb32, %bb35
  br i1 %_2773, label %bb39.preheader, label %bb42

bb39.preheader:                                   ; preds = %bb38.preheader
  %34 = zext i32 %start1.sroa.0.0 to i64
  br label %bb39

bb32:                                             ; preds = %bb30
  %indvars.iv.next = add nuw nsw i64 %indvars.iv, 1
  %lftr.wideiv = trunc i64 %indvars.iv.next to i32
  %exitcond.not = icmp eq i32 %spec.select.i, %lftr.wideiv
  br i1 %exitcond.not, label %bb38.preheader, label %bb30

bb42:                                             ; preds = %_RNvCs76KHTDODLsn_6kernel8put_byte.exit, %bb38.preheader
  %35 = icmp eq i8 %_0.i38, 53
  br i1 %35, label %bb1.i52, label %bb44

bb39:                                             ; preds = %bb39.preheader, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit
  %indvars.iv85 = phi i64 [ %34, %bb39.preheader ], [ %indvars.iv.next86, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit ]
  %36 = trunc nuw i64 %indvars.iv85 to i32
  %_38 = add i32 %header.sroa.0.178, %36
  %37 = zext i32 %_38 to i64
  %_3.i = inttoptr i64 %37 to ptr
  %_0.i49 = load volatile i8, ptr %_3.i, align 1
  br label %bb1.i50

bb1.i50:                                          ; preds = %bb1.i50, %bb39
  %_0.i1.i = load volatile i32, ptr inttoptr (i64 150994968 to ptr), align 8
  %_2.i = and i32 %_0.i1.i, 32
  %38 = icmp eq i32 %_2.i, 0
  br i1 %38, label %_RNvCs76KHTDODLsn_6kernel8put_byte.exit, label %bb1.i50

_RNvCs76KHTDODLsn_6kernel8put_byte.exit:          ; preds = %bb1.i50
  %_0.i = zext i8 %_0.i49 to i32
  store volatile i32 %_0.i, ptr inttoptr (i64 150994944 to ptr), align 16777216
  %indvars.iv.next86 = add nuw nsw i64 %indvars.iv85, 1
  %lftr.wideiv88 = trunc i64 %indvars.iv.next86 to i32
  %exitcond89.not = icmp eq i32 %spec.select.i, %lftr.wideiv88
  br i1 %exitcond89.not, label %bb42, label %bb39

bb1.i52:                                          ; preds = %bb42, %bb1.i52
  %_0.i1.i53 = load volatile i32, ptr inttoptr (i64 150994968 to ptr), align 8
  %_2.i54 = and i32 %_0.i1.i53, 32
  %39 = icmp eq i32 %_2.i54, 0
  br i1 %39, label %_RNvCs76KHTDODLsn_6kernel8put_byte.exit56, label %bb1.i52

_RNvCs76KHTDODLsn_6kernel8put_byte.exit56:        ; preds = %bb1.i52
  store volatile i32 47, ptr inttoptr (i64 150994944 to ptr), align 16777216
  br label %bb44

bb44:                                             ; preds = %_RNvCs76KHTDODLsn_6kernel8put_byte.exit56, %bb42
  %_0.i24.i = load volatile i8, ptr inttoptr (i64 65808 to ptr), align 16
  %40 = icmp eq i8 %_0.i24.i, 0
  br i1 %40, label %bb49, label %bb1.i.preheader.i

bb1.i.preheader.i:                                ; preds = %bb44, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i
  %_0.i7.in.i = phi i8 [ %_0.i2.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i ], [ %_0.i24.i, %bb44 ]
  %address.sroa.0.06.i = phi i32 [ %42, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i ], [ 65808, %bb44 ]
  br label %bb1.i.i57

bb1.i.i57:                                        ; preds = %bb1.i.i57, %bb1.i.preheader.i
  %_0.i1.i.i = load volatile i32, ptr inttoptr (i64 150994968 to ptr), align 8
  %_2.i.i = and i32 %_0.i1.i.i, 32
  %41 = icmp eq i32 %_2.i.i, 0
  br i1 %41, label %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i, label %bb1.i.i57

_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i:        ; preds = %bb1.i.i57
  %_0.i7.i58 = zext i8 %_0.i7.in.i to i32
  store volatile i32 %_0.i7.i58, ptr inttoptr (i64 150994944 to ptr), align 16777216
  %42 = add i32 %address.sroa.0.06.i, 1
  %43 = zext i32 %42 to i64
  %_3.i.i59 = inttoptr i64 %43 to ptr
  %_0.i2.i = load volatile i8, ptr %_3.i.i59, align 1
  %44 = icmp eq i8 %_0.i2.i, 0
  br i1 %44, label %bb49, label %bb1.i.preheader.i
}

; kernel::octal
; Function Attrs: nofree norecurse noredzone nounwind optsize memory(readwrite, target_mem0: none, target_mem1: none) uwtable
define internal fastcc noundef i32 @_RNvCs76KHTDODLsn_6kernel5octal(i32 noundef %address, i32 noundef range(i32 8, 13) %size) unnamed_addr #0 {
start:
  %wide.trip.count = zext nneg i32 %size to i64
  br label %bb2

bb16:                                             ; preds = %bb15
  %spec.select = select i1 %digits.sroa.0.1, i32 %value.sroa.0.3, i32 -1
  br label %bb20

bb2:                                              ; preds = %start, %bb15
  %indvars.iv = phi i64 [ 0, %start ], [ %indvars.iv.next, %bb15 ]
  %value.sroa.0.017 = phi i32 [ 0, %start ], [ %value.sroa.0.3, %bb15 ]
  %digits.sroa.0.0.off016 = phi i1 [ false, %start ], [ %digits.sroa.0.1, %bb15 ]
  %ended.sroa.0.0.off015 = phi i1 [ false, %start ], [ %ended.sroa.0.1.off0, %bb15 ]
  %0 = trunc nuw nsw i64 %indvars.iv to i32
  %_9 = add i32 %address, %0
  %1 = zext i32 %_9 to i64
  %_3.i = inttoptr i64 %1 to ptr
  %_0.i11 = load volatile i8, ptr %_3.i, align 1
  %_0.i = zext i8 %_0.i11 to i32
  switch i8 %_0.i11, label %bb8 [
    i8 0, label %bb5
    i8 32, label %bb5
  ]

bb20:                                             ; preds = %bb8, %bb16
  %value.sroa.0.2 = phi i32 [ %spec.select, %bb16 ], [ -1, %bb8 ]
  ret i32 %value.sroa.0.2

bb5:                                              ; preds = %bb2, %bb2
  %spec.select9 = select i1 %digits.sroa.0.0.off016, i1 true, i1 %ended.sroa.0.0.off015
  br label %bb15

bb8:                                              ; preds = %bb2
  %2 = add i8 %_0.i11, -56
  %3 = icmp ult i8 %2, -8
  %or.cond1 = or i1 %ended.sroa.0.0.off015, %3
  %_15 = icmp ugt i32 %value.sroa.0.017, 536870911
  %or.cond2 = select i1 %or.cond1, i1 true, i1 %_15
  br i1 %or.cond2, label %bb20, label %bb14

bb15:                                             ; preds = %bb5, %bb14
  %ended.sroa.0.1.off0 = phi i1 [ false, %bb14 ], [ %spec.select9, %bb5 ]
  %digits.sroa.0.1 = phi i1 [ true, %bb14 ], [ %digits.sroa.0.0.off016, %bb5 ]
  %value.sroa.0.3 = phi i32 [ %4, %bb14 ], [ %value.sroa.0.017, %bb5 ]
  %indvars.iv.next = add nuw nsw i64 %indvars.iv, 1
  %exitcond.not = icmp eq i64 %indvars.iv.next, %wide.trip.count
  br i1 %exitcond.not, label %bb16, label %bb2

bb14:                                             ; preds = %bb8
  %_18 = shl nuw i32 %value.sroa.0.017, 3
  %_17 = add i32 %_18, -48
  %4 = add i32 %_17, %_0.i
  br label %bb15
}

; kernel::newest
; Function Attrs: nofree norecurse noredzone nounwind optsize uwtable
define internal fastcc noundef range(i32 0, 4) i32 @_RNvCs76KHTDODLsn_6kernel6newest(i32 noundef range(i32 0, 167788544) %disk) unnamed_addr #1 {
start:
; call kernel::transfer
  %_2 = tail call fastcc noundef zeroext i1 @_RNvCs76KHTDODLsn_6kernel8transfer(i32 noundef %disk, i32 noundef 0, i32 noundef 1) #6
  br i1 %_2, label %bb2, label %bb21

bb2:                                              ; preds = %start
  %_0.i3.i = load volatile i32, ptr inttoptr (i64 1078018056 to ptr), align 8
  %_0.i4.i = load volatile i32, ptr inttoptr (i64 1078018048 to ptr), align 16384
  %0 = icmp eq i32 %_0.i4.i, 1163153230
  %_3.i = icmp ult i32 %_0.i3.i, 121
  %or.cond.i = and i1 %_3.i, %0
  br i1 %or.cond.i, label %bb4.i, label %_RNvCs76KHTDODLsn_6kernel10valid_note.exit

bb4.i:                                            ; preds = %bb2
; call kernel::checksum
  %_4.i = tail call fastcc noundef i32 @_RNvCs76KHTDODLsn_6kernel8checksum(i32 noundef %_0.i3.i) #6
  %_0.i5.i = load volatile i32, ptr inttoptr (i64 1078018060 to ptr), align 4
  %1 = icmp eq i32 %_4.i, %_0.i5.i
  br label %_RNvCs76KHTDODLsn_6kernel10valid_note.exit

_RNvCs76KHTDODLsn_6kernel10valid_note.exit:       ; preds = %bb2, %bb4.i
  %_0.sroa.0.0.off0.i = phi i1 [ %1, %bb4.i ], [ false, %bb2 ]
  %_0.i4 = load volatile i32, ptr inttoptr (i64 1078018052 to ptr), align 4
; call kernel::transfer
  %_5 = tail call fastcc noundef zeroext i1 @_RNvCs76KHTDODLsn_6kernel8transfer(i32 noundef %disk, i32 noundef 0, i32 noundef 2) #6
  br i1 %_5, label %bb7, label %bb21

bb21:                                             ; preds = %bb10, %bb17, %_RNvCs76KHTDODLsn_6kernel10valid_note.exit, %start, %bb18
  %_0.sroa.0.0 = phi i32 [ 0, %bb17 ], [ 1, %bb18 ], [ 3, %_RNvCs76KHTDODLsn_6kernel10valid_note.exit ], [ 3, %start ], [ 2, %bb10 ]
  ret i32 %_0.sroa.0.0

bb7:                                              ; preds = %_RNvCs76KHTDODLsn_6kernel10valid_note.exit
  %_0.i3.i5 = load volatile i32, ptr inttoptr (i64 1078018056 to ptr), align 8
  %_0.i4.i6 = load volatile i32, ptr inttoptr (i64 1078018048 to ptr), align 16384
  %2 = icmp eq i32 %_0.i4.i6, 1163153230
  %_3.i7 = icmp ult i32 %_0.i3.i5, 121
  %or.cond.i8 = and i1 %_3.i7, %2
  br i1 %or.cond.i8, label %_RNvCs76KHTDODLsn_6kernel10valid_note.exit13, label %bb17

_RNvCs76KHTDODLsn_6kernel10valid_note.exit13:     ; preds = %bb7
; call kernel::checksum
  %_4.i11 = tail call fastcc noundef i32 @_RNvCs76KHTDODLsn_6kernel8checksum(i32 noundef %_0.i3.i5) #6
  %_0.i5.i12 = load volatile i32, ptr inttoptr (i64 1078018060 to ptr), align 4
  %3 = icmp eq i32 %_4.i11, %_0.i5.i12
  br i1 %3, label %bb10, label %bb17

bb17:                                             ; preds = %bb7, %_RNvCs76KHTDODLsn_6kernel10valid_note.exit13
  br i1 %_0.sroa.0.0.off0.i, label %bb18, label %bb21

bb10:                                             ; preds = %_RNvCs76KHTDODLsn_6kernel10valid_note.exit13
  %_0.i14 = load volatile i32, ptr inttoptr (i64 1078018052 to ptr), align 4
  %_0.i = sub i32 %_0.i14, %_0.i4
  %or.cond = icmp slt i32 %_0.i, 1
  %or.cond1.not = and i1 %_0.sroa.0.0.off0.i, %or.cond
  br i1 %or.cond1.not, label %bb18, label %bb21

bb18:                                             ; preds = %bb10, %bb17
  br label %bb21
}

; kernel::decimal
; Function Attrs: nofree noredzone nounwind optsize memory(readwrite, target_mem0: none, target_mem1: none) uwtable
define internal fastcc void @_RNvCs76KHTDODLsn_6kernel7decimal(i32 noundef range(i32 0, 4096) %value) unnamed_addr #2 {
start:
  %_2 = icmp samesign ugt i32 %value, 9
  br i1 %_2, label %bb1, label %bb1.i.preheader

bb1.i.preheader:                                  ; preds = %bb1, %start
  br label %bb1.i

bb1.i:                                            ; preds = %bb1.i.preheader, %bb1.i
  %_0.i1.i = load volatile i32, ptr inttoptr (i64 150994968 to ptr), align 8
  %_2.i = and i32 %_0.i1.i, 32
  %0 = icmp eq i32 %_2.i, 0
  br i1 %0, label %_RNvCs76KHTDODLsn_6kernel8put_byte.exit, label %bb1.i

_RNvCs76KHTDODLsn_6kernel8put_byte.exit:          ; preds = %bb1.i
  %_7.lhs.trunc = trunc nuw nsw i32 %value to i16
  %_72 = urem i16 %_7.lhs.trunc, 10
  %1 = or disjoint i16 %_72, 48
  %_6 = zext nneg i16 %1 to i32
  store volatile i32 %_6, ptr inttoptr (i64 150994944 to ptr), align 16777216
  ret void

bb1:                                              ; preds = %start
  %_4.lhs.trunc = trunc nuw nsw i32 %value to i16
  %_41 = udiv i16 %_4.lhs.trunc, 10
  %_4.zext = zext nneg i16 %_41 to i32
; call kernel::decimal
  tail call fastcc void @_RNvCs76KHTDODLsn_6kernel7decimal(i32 noundef %_4.zext) #6
  br label %bb1.i.preheader
}

; kernel::checksum
; Function Attrs: nofree norecurse noredzone nounwind optsize memory(readwrite, target_mem0: none, target_mem1: none) uwtable
define internal fastcc noundef i32 @_RNvCs76KHTDODLsn_6kernel8checksum(i32 noundef range(i32 0, 121) %count) unnamed_addr #0 {
start:
  br label %bb2

bb6.preheader:                                    ; preds = %_RNvCs76KHTDODLsn_6kernel8crc_byte.exit
  %_1122.not = icmp eq i32 %count, 0
  br i1 %_1122.not, label %bb10, label %bb7.preheader

bb7.preheader:                                    ; preds = %bb6.preheader
  %wide.trip.count = zext nneg i32 %count to i64
  br label %bb7

bb2:                                              ; preds = %start, %_RNvCs76KHTDODLsn_6kernel8crc_byte.exit
  %indvars.iv = phi i64 [ 4, %start ], [ %indvars.iv.next, %_RNvCs76KHTDODLsn_6kernel8crc_byte.exit ]
  %sum.sroa.0.021 = phi i32 [ -1, %start ], [ %spec.select.i, %_RNvCs76KHTDODLsn_6kernel8crc_byte.exit ]
  %0 = or disjoint i64 %indvars.iv, 1078018048
  %_3.i = inttoptr i64 %0 to ptr
  %_0.i11 = load volatile i8, ptr %_3.i, align 1
  %_0.i = zext i8 %_0.i11 to i32
  %1 = xor i32 %sum.sroa.0.021, %_0.i
  br label %bb2.i

bb2.i:                                            ; preds = %bb2.i, %bb2
  %sum.sroa.0.06.i = phi i32 [ %1, %bb2 ], [ %spec.select.i, %bb2.i ]
  %i.sroa.0.05.i = phi i32 [ 0, %bb2 ], [ %5, %bb2.i ]
  %bit.i = and i32 %sum.sroa.0.06.i, 1
  %2 = lshr i32 %sum.sroa.0.06.i, 1
  %3 = icmp eq i32 %bit.i, 0
  %4 = xor i32 %2, -306674912
  %spec.select.i = select i1 %3, i32 %2, i32 %4
  %5 = add nuw nsw i32 %i.sroa.0.05.i, 1
  %exitcond.not.i = icmp eq i32 %5, 8
  br i1 %exitcond.not.i, label %_RNvCs76KHTDODLsn_6kernel8crc_byte.exit, label %bb2.i

_RNvCs76KHTDODLsn_6kernel8crc_byte.exit:          ; preds = %bb2.i
  %indvars.iv.next = add nuw nsw i64 %indvars.iv, 1
  %exitcond.not = icmp eq i64 %indvars.iv.next, 12
  br i1 %exitcond.not, label %bb6.preheader, label %bb2

bb10:                                             ; preds = %_RNvCs76KHTDODLsn_6kernel8crc_byte.exit19, %bb6.preheader
  %sum.sroa.0.1.lcssa = phi i32 [ %spec.select.i, %bb6.preheader ], [ %spec.select.i17, %_RNvCs76KHTDODLsn_6kernel8crc_byte.exit19 ]
  %_0 = xor i32 %sum.sroa.0.1.lcssa, -1
  ret i32 %_0

bb7:                                              ; preds = %bb7.preheader, %_RNvCs76KHTDODLsn_6kernel8crc_byte.exit19
  %indvars.iv27 = phi i64 [ 0, %bb7.preheader ], [ %indvars.iv.next28, %_RNvCs76KHTDODLsn_6kernel8crc_byte.exit19 ]
  %sum.sroa.0.124 = phi i32 [ %spec.select.i, %bb7.preheader ], [ %spec.select.i17, %_RNvCs76KHTDODLsn_6kernel8crc_byte.exit19 ]
  %6 = add nuw nsw i64 %indvars.iv27, 1078018064
  %_3.i8 = inttoptr i64 %6 to ptr
  %_0.i12 = load volatile i8, ptr %_3.i8, align 1
  %_0.i10 = zext i8 %_0.i12 to i32
  %7 = xor i32 %sum.sroa.0.124, %_0.i10
  br label %bb2.i13

bb2.i13:                                          ; preds = %bb2.i13, %bb7
  %sum.sroa.0.06.i14 = phi i32 [ %7, %bb7 ], [ %spec.select.i17, %bb2.i13 ]
  %i.sroa.0.05.i15 = phi i32 [ 0, %bb7 ], [ %11, %bb2.i13 ]
  %bit.i16 = and i32 %sum.sroa.0.06.i14, 1
  %8 = lshr i32 %sum.sroa.0.06.i14, 1
  %9 = icmp eq i32 %bit.i16, 0
  %10 = xor i32 %8, -306674912
  %spec.select.i17 = select i1 %9, i32 %8, i32 %10
  %11 = add nuw nsw i32 %i.sroa.0.05.i15, 1
  %exitcond.not.i18 = icmp eq i32 %11, 8
  br i1 %exitcond.not.i18, label %_RNvCs76KHTDODLsn_6kernel8crc_byte.exit19, label %bb2.i13

_RNvCs76KHTDODLsn_6kernel8crc_byte.exit19:        ; preds = %bb2.i13
  %indvars.iv.next28 = add nuw nsw i64 %indvars.iv27, 1
  %exitcond31.not = icmp eq i64 %indvars.iv.next28, %wide.trip.count
  br i1 %exitcond31.not, label %bb10, label %bb7
}

; kernel::transfer
; Function Attrs: nofree norecurse noredzone nounwind optsize uwtable
define internal fastcc noundef zeroext i1 @_RNvCs76KHTDODLsn_6kernel8transfer(i32 noundef range(i32 0, 167788544) %base, i32 noundef range(i32 0, 5) %op, i32 noundef range(i32 0, 4) %sector) unnamed_addr #1 {
start:
  %0 = icmp eq i32 %base, 0
  br i1 %0, label %bb56, label %bb1

bb1:                                              ; preds = %start
  %_5 = add nuw nsw i32 %base, 112
  %1 = zext nneg i32 %_5 to i64
  %_2.i18 = inttoptr i64 %1 to ptr
  %_0.i22 = load volatile i32, ptr %_2.i18, align 4
  %2 = icmp eq i32 %_0.i22, 15
  br i1 %2, label %bb5, label %bb56

bb5:                                              ; preds = %bb1
  %_0.i23 = load volatile i16, ptr inttoptr (i64 1078005762 to ptr), align 2
  %_0.i24 = load volatile i16, ptr inttoptr (i64 1078009858 to ptr), align 2
  %_7.not = icmp eq i16 %_0.i24, %_0.i23
  br i1 %_7.not, label %bb10, label %bb8

bb10:                                             ; preds = %bb5
  store volatile i32 %op, ptr inttoptr (i64 1078013952 to ptr), align 4096
  store volatile i32 0, ptr inttoptr (i64 1078013956 to ptr), align 4
  store volatile i32 %sector, ptr inttoptr (i64 1078013960 to ptr), align 8
  store volatile i32 0, ptr inttoptr (i64 1078013964 to ptr), align 4
  store volatile i8 -1, ptr inttoptr (i64 1078013968 to ptr), align 16
  %3 = icmp eq i32 %op, 4
  store volatile i32 1078013952, ptr inttoptr (i64 1078001664 to ptr), align 65536
  store volatile i32 0, ptr inttoptr (i64 1078001668 to ptr), align 4
  store volatile i32 16, ptr inttoptr (i64 1078001672 to ptr), align 8
  store volatile i16 1, ptr inttoptr (i64 1078001676 to ptr), align 4
  br i1 %3, label %bb22, label %bb17

bb8:                                              ; preds = %bb5
  %_0.i1.i = load volatile i32, ptr %_2.i18, align 4
  %_4.i26 = or i32 %_0.i1.i, 128
  store volatile i32 %_4.i26, ptr %_2.i18, align 4
  br label %bb56

bb17:                                             ; preds = %bb10
  store volatile i16 1, ptr inttoptr (i64 1078001678 to ptr), align 2
  %4 = icmp eq i32 %op, 0
  %spec.select3 = select i1 %4, i32 513, i32 1
  store volatile i32 1078018048, ptr inttoptr (i64 1078001680 to ptr), align 16
  store volatile i32 0, ptr inttoptr (i64 1078001684 to ptr), align 4
  store volatile i32 512, ptr inttoptr (i64 1078001688 to ptr), align 8
  %_4.i2.i = select i1 %4, i16 3, i16 1
  store volatile i16 %_4.i2.i, ptr inttoptr (i64 1078001692 to ptr), align 4
  br label %bb22

bb22:                                             ; preds = %bb10, %bb17
  %.sink = phi ptr [ inttoptr (i64 1078001694 to ptr), %bb17 ], [ inttoptr (i64 1078001678 to ptr), %bb10 ]
  %needed.sroa.0.0 = phi i32 [ %spec.select3, %bb17 ], [ 1, %bb10 ]
  store volatile i16 2, ptr %.sink, align 2
  store volatile i32 1078013968, ptr inttoptr (i64 1078001696 to ptr), align 32
  store volatile i32 0, ptr inttoptr (i64 1078001700 to ptr), align 4
  store volatile i32 1, ptr inttoptr (i64 1078001704 to ptr), align 8
  store volatile i16 2, ptr inttoptr (i64 1078001708 to ptr), align 4
  store volatile i16 0, ptr inttoptr (i64 1078001710 to ptr), align 2
  %5 = and i16 %_0.i23, 7
  %slot = zext nneg i16 %5 to i32
  %_24 = shl nuw nsw i32 %slot, 1
  %_23 = add nuw nsw i32 %_24, 1078005764
  %6 = zext nneg i32 %_23 to i64
  %_3.i = inttoptr i64 %6 to ptr
  store volatile i16 0, ptr %_3.i, align 2
  fence seq_cst
  %_27 = add i16 %_0.i23, 1
  store volatile i16 %_27, ptr inttoptr (i64 1078005762 to ptr), align 2
  fence seq_cst
  %_31 = add nuw nsw i32 %base, 80
  %7 = zext nneg i32 %_31 to i64
  %_3.i21 = inttoptr i64 %7 to ptr
  store volatile i32 0, ptr %_3.i21, align 4
  %_0.i2741 = load volatile i16, ptr inttoptr (i64 1078009858 to ptr), align 2
  %_3342 = icmp eq i16 %_0.i2741, %_0.i23
  br i1 %_3342, label %bb31, label %bb35

bb29:                                             ; preds = %bb31
  %8 = add nuw nsw i32 %waits.sroa.0.043, 1
  %_0.i27 = load volatile i16, ptr inttoptr (i64 1078009858 to ptr), align 2
  %_33 = icmp eq i16 %_0.i27, %_0.i23
  br i1 %_33, label %bb31, label %bb35

bb35:                                             ; preds = %bb29, %bb22
  fence seq_cst
  %_0.i28 = load volatile i16, ptr inttoptr (i64 1078009858 to ptr), align 2
  %_39.not = icmp eq i16 %_0.i28, %_27
  br i1 %_39.not, label %bb39, label %bb42

bb31:                                             ; preds = %bb22, %bb29
  %waits.sroa.0.043 = phi i32 [ %8, %bb29 ], [ 0, %bb22 ]
  %9 = icmp eq i32 %waits.sroa.0.043, 5000000
  br i1 %9, label %bb32, label %bb29

bb39:                                             ; preds = %bb35
  %_43 = shl nuw nsw i32 %slot, 3
  %_42 = or disjoint i32 %_43, 1078009860
  %10 = zext nneg i32 %_42 to i64
  %_2.i16 = inttoptr i64 %10 to ptr
  %_0.i29 = load volatile i32, ptr %_2.i16, align 4
  %11 = icmp eq i32 %_0.i29, 0
  br i1 %11, label %bb44, label %bb42

bb44:                                             ; preds = %bb39
  %_46 = add nuw nsw i32 %base, 96
  %12 = zext nneg i32 %_46 to i64
  %_2.i14 = inttoptr i64 %12 to ptr
  %_0.i30 = load volatile i32, ptr %_2.i14, align 4
  %13 = icmp eq i32 %_0.i30, 0
  br i1 %13, label %bb48, label %bb46

bb48:                                             ; preds = %bb46, %bb44
  %_0.i31 = load volatile i8, ptr inttoptr (i64 1078013968 to ptr), align 16
  %14 = icmp eq i8 %_0.i31, 0
  br i1 %14, label %bb50, label %bb56

bb46:                                             ; preds = %bb44
  %_48 = add nuw nsw i32 %base, 100
  %15 = zext nneg i32 %_48 to i64
  %_3.i20 = inttoptr i64 %15 to ptr
  store volatile i32 %_0.i30, ptr %_3.i20, align 4
  br label %bb48

bb50:                                             ; preds = %bb48
  %_51 = add nuw nsw i32 %_43, 1078009864
  %16 = zext nneg i32 %_51 to i64
  %_2.i12 = inttoptr i64 %16 to ptr
  %_0.i32 = load volatile i32, ptr %_2.i12, align 8
  %17 = icmp eq i32 %_0.i32, %needed.sroa.0.0
  br label %bb56

bb42:                                             ; preds = %bb39, %bb35
  %_0.i1.i35 = load volatile i32, ptr %_2.i18, align 4
  %_4.i36 = or i32 %_0.i1.i35, 128
  store volatile i32 %_4.i36, ptr %_2.i18, align 4
  br label %bb56

bb32:                                             ; preds = %bb31
  %_0.i1.i39 = load volatile i32, ptr %_2.i18, align 4
  %_4.i40 = or i32 %_0.i1.i39, 128
  store volatile i32 %_4.i40, ptr %_2.i18, align 4
  br label %bb56

bb56:                                             ; preds = %bb42, %bb32, %bb50, %bb48, %start, %bb1, %bb8
  %_0.sroa.0.1.off0 = phi i1 [ false, %start ], [ false, %bb8 ], [ false, %bb1 ], [ false, %bb32 ], [ false, %bb42 ], [ %17, %bb50 ], [ false, %bb48 ]
  ret i1 %_0.sroa.0.1.off0
}

; Function Attrs: nofree noredzone noreturn nounwind optsize uwtable
define dso_local void @firmware_main() unnamed_addr #3 section ".text.entry" {
start:
  store volatile i32 0, ptr inttoptr (i64 150994992 to ptr), align 16
  store volatile i32 0, ptr inttoptr (i64 150995000 to ptr), align 8
  store volatile i32 2047, ptr inttoptr (i64 150995012 to ptr), align 4
  store volatile i32 13, ptr inttoptr (i64 150994980 to ptr), align 4
  store volatile i32 1, ptr inttoptr (i64 150994984 to ptr), align 8
  store volatile i32 96, ptr inttoptr (i64 150994988 to ptr), align 4
  store volatile i8 -128, ptr inttoptr (i64 134218785 to ptr), align 1
  store volatile i8 1, ptr inttoptr (i64 134219809 to ptr), align 1
  store volatile i32 2, ptr inttoptr (i64 134217988 to ptr), align 4
  store volatile i32 255, ptr inttoptr (i64 134283268 to ptr), align 4
  store volatile i32 1, ptr inttoptr (i64 134283264 to ptr), align 65536
  store volatile i32 1, ptr inttoptr (i64 134217728 to ptr), align 134217728
  store volatile i32 16, ptr inttoptr (i64 150995000 to ptr), align 8
  store volatile i32 769, ptr inttoptr (i64 150994992 to ptr), align 16
  store volatile i32 0, ptr inttoptr (i64 1077942272 to ptr), align 2048
  %_0.i24.i = load volatile i8, ptr inttoptr (i64 65536 to ptr), align 65536
  %0 = icmp eq i8 %_0.i24.i, 0
  br i1 %0, label %bb2.i.preheader, label %bb1.i.preheader.i

bb1.i.preheader.i:                                ; preds = %start, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i
  %_0.i7.in.i = phi i8 [ %_0.i2.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i ], [ %_0.i24.i, %start ]
  %address.sroa.0.06.i = phi i32 [ %2, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i ], [ 65536, %start ]
  br label %bb1.i.i

bb1.i.i:                                          ; preds = %bb1.i.i, %bb1.i.preheader.i
  %_0.i1.i.i = load volatile i32, ptr inttoptr (i64 150994968 to ptr), align 8
  %_2.i.i = and i32 %_0.i1.i.i, 32
  %1 = icmp eq i32 %_2.i.i, 0
  br i1 %1, label %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i, label %bb1.i.i

_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i:        ; preds = %bb1.i.i
  %_0.i7.i = zext i8 %_0.i7.in.i to i32
  store volatile i32 %_0.i7.i, ptr inttoptr (i64 150994944 to ptr), align 16777216
  %2 = add i32 %address.sroa.0.06.i, 1
  %3 = zext i32 %2 to i64
  %_3.i.i = inttoptr i64 %3 to ptr
  %_0.i2.i = load volatile i8, ptr %_3.i.i, align 1
  %4 = icmp eq i8 %_0.i2.i, 0
  br i1 %4, label %bb2.i.preheader, label %bb1.i.preheader.i

bb2.i.preheader:                                  ; preds = %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i, %start
  br label %bb2.i

bb2.i:                                            ; preds = %bb2.i.preheader, %bb13.i
  %indvars.iv.i = phi i64 [ %indvars.iv.next.i, %bb13.i ], [ 167772160, %bb2.i.preheader ]
  %_2.i8.i = inttoptr i64 %indvars.iv.i to ptr
  %_0.i10.i = load volatile i32, ptr %_2.i8.i, align 512
  %5 = icmp eq i32 %_0.i10.i, 1953655158
  br i1 %5, label %bb4.i, label %bb13.i

bb4.i:                                            ; preds = %bb2.i
  %6 = or disjoint i64 %indvars.iv.i, 4
  %_2.i6.i = inttoptr i64 %6 to ptr
  %_0.i11.i = load volatile i32, ptr %_2.i6.i, align 4
  %7 = icmp eq i32 %_0.i11.i, 2
  br i1 %7, label %bb6.i, label %bb13.i

bb6.i:                                            ; preds = %bb4.i
  %8 = or disjoint i64 %indvars.iv.i, 8
  %_2.i.i14 = inttoptr i64 %8 to ptr
  %_0.i12.i = load volatile i32, ptr %_2.i.i14, align 8
  %9 = icmp eq i32 %_0.i12.i, 2
  br i1 %9, label %bb8.i, label %bb13.i

bb8.i:                                            ; preds = %bb6.i
  %10 = trunc nuw nsw i64 %indvars.iv.i to i32
  %_3.i.i15 = and i64 %indvars.iv.i, 4294966784
  %11 = or disjoint i64 %_3.i.i15, 112
  %_3.i44.i.i = inttoptr i64 %11 to ptr
  store volatile i32 0, ptr %_3.i44.i.i, align 16
  %_0.i4580.i.i = load volatile i32, ptr %_3.i44.i.i, align 16
  %12 = icmp eq i32 %_0.i4580.i.i, 0
  br i1 %12, label %bb7.i.i, label %bb4.i.i

bb2.i.i:                                          ; preds = %bb4.i.i
  %13 = add nuw nsw i32 %waits.sroa.0.081.i.i, 1
  %_0.i45.i.i = load volatile i32, ptr %_3.i44.i.i, align 16
  %14 = icmp eq i32 %_0.i45.i.i, 0
  br i1 %14, label %bb7.i.i, label %bb4.i.i

bb7.i.i:                                          ; preds = %bb2.i.i, %bb8.i
  store volatile i32 1, ptr %_3.i44.i.i, align 16
  store volatile i32 3, ptr %_3.i44.i.i, align 16
  %15 = or disjoint i64 %_3.i.i15, 20
  %_3.i41.i.i = inttoptr i64 %15 to ptr
  store volatile i32 0, ptr %_3.i41.i.i, align 4
  %16 = or disjoint i64 %_3.i.i15, 16
  %_2.i22.i.i = inttoptr i64 %16 to ptr
  %_0.i46.i.i = load volatile i32, ptr %_2.i22.i.i, align 16
  store volatile i32 1, ptr %_3.i41.i.i, align 4
  %_0.i47.i.i = load volatile i32, ptr %_2.i22.i.i, align 16
  %17 = and i32 %_0.i46.i.i, 544
  %or.cond1.i.i = icmp ne i32 %17, 512
  %_18.i.i = and i32 %_0.i47.i.i, 1
  %18 = icmp eq i32 %_18.i.i, 0
  %or.cond2.i.i = or i1 %or.cond1.i.i, %18
  br i1 %or.cond2.i.i, label %bb84.sink.split.i.i, label %bb21.i.i

bb4.i.i:                                          ; preds = %bb8.i, %bb2.i.i
  %waits.sroa.0.081.i.i = phi i32 [ %13, %bb2.i.i ], [ 0, %bb8.i ]
  %19 = icmp eq i32 %waits.sroa.0.081.i.i, 1000000
  br i1 %19, label %_RNvCs76KHTDODLsn_6kernel10mount_disk.exit, label %bb2.i.i

bb21.i.i:                                         ; preds = %bb7.i.i
  %20 = or disjoint i64 %_3.i.i15, 36
  %_3.i39.i.i = inttoptr i64 %20 to ptr
  store volatile i32 0, ptr %_3.i39.i.i, align 4
  %21 = or disjoint i64 %_3.i.i15, 32
  %_3.i38.i.i = inttoptr i64 %21 to ptr
  store volatile i32 512, ptr %_3.i38.i.i, align 32
  store volatile i32 1, ptr %_3.i39.i.i, align 4
  store volatile i32 1, ptr %_3.i38.i.i, align 32
  store volatile i32 11, ptr %_3.i44.i.i, align 16
  %_0.i49.i.i = load volatile i32, ptr %_3.i44.i.i, align 16
  %22 = icmp eq i32 %_0.i49.i.i, 11
  br i1 %22, label %bb30.i.i, label %bb84.sink.split.i.i

bb30.i.i:                                         ; preds = %bb21.i.i
  %23 = or disjoint i64 %_3.i.i15, 252
  %_2.i16.i.i = inttoptr i64 %23 to ptr
  %_0.i50.i.i = load volatile i32, ptr %_2.i16.i.i, align 4
  %24 = or disjoint i64 %_3.i.i15, 256
  %_2.i14.i.i = inttoptr i64 %24 to ptr
  %_0.i51.i.i = load volatile i32, ptr %_2.i14.i.i, align 256
  %25 = or disjoint i64 %_3.i.i15, 260
  %_2.i12.i.i = inttoptr i64 %25 to ptr
  %_0.i52.i.i = load volatile i32, ptr %_2.i12.i.i, align 4
  %_0.i53.i.i = load volatile i32, ptr %_2.i16.i.i, align 4
  %_35.not.i.i = icmp eq i32 %_0.i50.i.i, %_0.i53.i.i
  br i1 %_35.not.i.i, label %bb36.i.i, label %bb84.sink.split.i.i

bb36.i.i:                                         ; preds = %bb30.i.i
  %26 = icmp eq i32 %_0.i51.i.i, 8
  %27 = icmp eq i32 %_0.i52.i.i, 0
  %or.cond.i.i = and i1 %26, %27
  br i1 %or.cond.i.i, label %bb40.i.i, label %bb84.sink.split.i.i

bb40.i.i:                                         ; preds = %bb36.i.i
  %28 = or disjoint i64 %_3.i.i15, 48
  %_3.i34.i.i = inttoptr i64 %28 to ptr
  store volatile i32 0, ptr %_3.i34.i.i, align 16
  %29 = or disjoint i64 %_3.i.i15, 68
  %_2.i8.i.i = inttoptr i64 %29 to ptr
  %_0.i62.i.i = load volatile i32, ptr %_2.i8.i.i, align 4
  %30 = icmp eq i32 %_0.i62.i.i, 0
  br i1 %30, label %bb44.i.i, label %bb84.sink.split.i.i

bb44.i.i:                                         ; preds = %bb40.i.i
  %31 = or disjoint i64 %_3.i.i15, 52
  %_2.i.i.i = inttoptr i64 %31 to ptr
  %_0.i63.i.i = load volatile i32, ptr %_2.i.i.i, align 4
  %_42.i.i = icmp ult i32 %_0.i63.i.i, 8
  br i1 %_42.i.i, label %bb84.sink.split.i.i, label %bb49.i.i

bb49.i.i:                                         ; preds = %bb44.i.i
  store volatile i16 1, ptr inttoptr (i64 1078005760 to ptr), align 4096
  store volatile i16 0, ptr inttoptr (i64 1078005762 to ptr), align 2
  store volatile i16 0, ptr inttoptr (i64 1078009856 to ptr), align 8192
  store volatile i16 0, ptr inttoptr (i64 1078009858 to ptr), align 2
  %32 = or disjoint i64 %_3.i.i15, 56
  %_3.i33.i.i = inttoptr i64 %32 to ptr
  store volatile i32 8, ptr %_3.i33.i.i, align 8
  %33 = or disjoint i64 %_3.i.i15, 128
  %_3.i32.i.i = inttoptr i64 %33 to ptr
  store volatile i32 1078001664, ptr %_3.i32.i.i, align 128
  %34 = or disjoint i64 %_3.i.i15, 132
  %_3.i31.i.i = inttoptr i64 %34 to ptr
  store volatile i32 0, ptr %_3.i31.i.i, align 4
  %35 = or disjoint i64 %_3.i.i15, 144
  %_3.i30.i.i = inttoptr i64 %35 to ptr
  store volatile i32 1078005760, ptr %_3.i30.i.i, align 16
  %36 = or disjoint i64 %_3.i.i15, 148
  %_3.i29.i.i = inttoptr i64 %36 to ptr
  store volatile i32 0, ptr %_3.i29.i.i, align 4
  %37 = or disjoint i64 %_3.i.i15, 160
  %_3.i28.i.i = inttoptr i64 %37 to ptr
  store volatile i32 1078009856, ptr %_3.i28.i.i, align 32
  %38 = or disjoint i64 %_3.i.i15, 164
  %_3.i27.i.i = inttoptr i64 %38 to ptr
  store volatile i32 0, ptr %_3.i27.i.i, align 4
  fence seq_cst
  store volatile i32 1, ptr %_2.i8.i.i, align 4
  store volatile i32 15, ptr %_3.i44.i.i, align 16
; call kernel::transfer
  %_67.i.i = tail call fastcc noundef zeroext i1 @_RNvCs76KHTDODLsn_6kernel8transfer(i32 noundef range(i32 0, 167788544) %10, i32 noundef 0, i32 noundef 0) #6
  br i1 %_67.i.i, label %bb65.i.i, label %bb84.sink.split.i.i

bb65.i.i:                                         ; preds = %bb49.i.i
  %_0.i68.i.i = load volatile i32, ptr inttoptr (i64 1078018048 to ptr), align 16384
  %39 = icmp eq i32 %_0.i68.i.i, 1414288210
  br i1 %39, label %bb70.i.i, label %bb84.sink.split.i.i

bb70.i.i:                                         ; preds = %bb65.i.i
  %_0.i69.i.i = load volatile i32, ptr inttoptr (i64 1078018052 to ptr), align 4
  %40 = icmp eq i32 %_0.i69.i.i, 911036993
  br i1 %40, label %bb73.i.i, label %bb84.sink.split.i.i

bb73.i.i:                                         ; preds = %bb70.i.i
  %_0.i70.i.i = load volatile i32, ptr inttoptr (i64 1078018056 to ptr), align 8
  %41 = icmp eq i32 %_0.i70.i.i, 1414483508
  br i1 %41, label %bb76.i.i, label %bb84.sink.split.i.i

bb76.i.i:                                         ; preds = %bb73.i.i
  %_0.i71.i.i = load volatile i32, ptr inttoptr (i64 1078018060 to ptr), align 4
  %42 = icmp eq i32 %_0.i71.i.i, 3241541
  br i1 %42, label %_RNvCs76KHTDODLsn_6kernel10mount_disk.exit, label %bb84.sink.split.i.i

bb84.sink.split.i.i:                              ; preds = %bb76.i.i, %bb73.i.i, %bb70.i.i, %bb65.i.i, %bb49.i.i, %bb44.i.i, %bb40.i.i, %bb36.i.i, %bb30.i.i, %bb21.i.i, %bb7.i.i
  %_0.i1.i56.i.i = load volatile i32, ptr %_3.i44.i.i, align 16
  %_4.i57.i.i = or i32 %_0.i1.i56.i.i, 128
  store volatile i32 %_4.i57.i.i, ptr %_3.i44.i.i, align 16
  br label %_RNvCs76KHTDODLsn_6kernel10mount_disk.exit

bb13.i:                                           ; preds = %bb6.i, %bb4.i, %bb2.i
  %indvars.iv.next.i = add nuw nsw i64 %indvars.iv.i, 512
  %_2.i = icmp samesign ult i64 %indvars.iv.i, 167788032
  br i1 %_2.i, label %bb2.i, label %_RNvCs76KHTDODLsn_6kernel10mount_disk.exit

_RNvCs76KHTDODLsn_6kernel10mount_disk.exit:       ; preds = %bb13.i, %bb4.i.i, %bb76.i.i, %bb84.sink.split.i.i
  %_0.sroa.0.0.i = phi i32 [ 0, %bb4.i.i ], [ 0, %bb84.sink.split.i.i ], [ %10, %bb76.i.i ], [ 0, %bb13.i ]
  %_0.i24.i16 = load volatile i8, ptr inttoptr (i64 65560 to ptr), align 8
  %43 = icmp eq i8 %_0.i24.i16, 0
  br i1 %43, label %_RNvCs76KHTDODLsn_6kernel3say.exit27, label %bb1.i.preheader.i17

bb1.i.preheader.i17:                              ; preds = %_RNvCs76KHTDODLsn_6kernel10mount_disk.exit, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i23
  %_0.i7.in.i18 = phi i8 [ %_0.i2.i26, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i23 ], [ %_0.i24.i16, %_RNvCs76KHTDODLsn_6kernel10mount_disk.exit ]
  %address.sroa.0.06.i19 = phi i32 [ %45, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i23 ], [ 65560, %_RNvCs76KHTDODLsn_6kernel10mount_disk.exit ]
  br label %bb1.i.i20

bb1.i.i20:                                        ; preds = %bb1.i.i20, %bb1.i.preheader.i17
  %_0.i1.i.i21 = load volatile i32, ptr inttoptr (i64 150994968 to ptr), align 8
  %_2.i.i22 = and i32 %_0.i1.i.i21, 32
  %44 = icmp eq i32 %_2.i.i22, 0
  br i1 %44, label %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i23, label %bb1.i.i20

_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i23:      ; preds = %bb1.i.i20
  %_0.i7.i24 = zext i8 %_0.i7.in.i18 to i32
  store volatile i32 %_0.i7.i24, ptr inttoptr (i64 150994944 to ptr), align 16777216
  %45 = add i32 %address.sroa.0.06.i19, 1
  %46 = zext i32 %45 to i64
  %_3.i.i25 = inttoptr i64 %46 to ptr
  %_0.i2.i26 = load volatile i8, ptr %_3.i.i25, align 1
  %47 = icmp eq i8 %_0.i2.i26, 0
  br i1 %47, label %_RNvCs76KHTDODLsn_6kernel3say.exit27, label %bb1.i.preheader.i17

_RNvCs76KHTDODLsn_6kernel3say.exit27:             ; preds = %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i23, %_RNvCs76KHTDODLsn_6kernel10mount_disk.exit
  %48 = icmp eq i32 %_0.sroa.0.0.i, 0
  %_40.i = add nuw nsw i32 %_0.sroa.0.0.i, 112
  %49 = zext nneg i32 %_40.i to i64
  %_2.i23.i = inttoptr i64 %49 to ptr
  br label %bb6.outer

bb6.outer:                                        ; preds = %bb6.outer.backedge, %_RNvCs76KHTDODLsn_6kernel3say.exit27
  %after_cr.sroa.0.0.off0.ph = phi i1 [ false, %_RNvCs76KHTDODLsn_6kernel3say.exit27 ], [ %after_cr.sroa.0.0.off0.ph.be, %bb6.outer.backedge ]
  %overflow.sroa.0.0.off0.ph = phi i1 [ false, %_RNvCs76KHTDODLsn_6kernel3say.exit27 ], [ %overflow.sroa.0.0.off0.ph.be, %bb6.outer.backedge ]
  %len.sroa.0.0.ph = phi i32 [ 0, %_RNvCs76KHTDODLsn_6kernel3say.exit27 ], [ %len.sroa.0.0.ph.be, %bb6.outer.backedge ]
  br label %bb6

bb6:                                              ; preds = %bb6.outer, %bb10
  %after_cr.sroa.0.0.off0 = phi i1 [ false, %bb10 ], [ %after_cr.sroa.0.0.off0.ph, %bb6.outer ]
  br label %bb1.i

bb1.i:                                            ; preds = %bb1.i.backedge, %bb6
  %_0.i2.i28 = load volatile i32, ptr inttoptr (i64 150994968 to ptr), align 8
  %_1.i = and i32 %_0.i2.i28, 16
  %50 = icmp eq i32 %_1.i, 0
  br i1 %50, label %bb5.i, label %bb3.i

bb5.i:                                            ; preds = %bb1.i
  %_0.i3.i = load volatile i32, ptr inttoptr (i64 150994944 to ptr), align 16777216
  %_5.i = and i32 %_0.i3.i, 3840
  %51 = icmp eq i32 %_5.i, 0
  br i1 %51, label %_RNvCs76KHTDODLsn_6kernel8get_byte.exit, label %bb8.i29

bb3.i:                                            ; preds = %bb1.i
  tail call void @llvm.aarch64.hint(i32 3)
  br label %bb1.i.backedge

bb8.i29:                                          ; preds = %bb5.i
  store volatile i32 0, ptr inttoptr (i64 150994948 to ptr), align 4
  br label %bb1.i.backedge

bb1.i.backedge:                                   ; preds = %bb8.i29, %bb3.i
  br label %bb1.i

_RNvCs76KHTDODLsn_6kernel8get_byte.exit:          ; preds = %bb5.i
  %trunc = trunc i32 %_0.i3.i to i8
  switch i8 %trunc, label %bb25 [
    i8 13, label %bb12
    i8 10, label %bb10
    i8 8, label %bb20
    i8 127, label %bb20
  ]

bb10:                                             ; preds = %_RNvCs76KHTDODLsn_6kernel8get_byte.exit
  br i1 %after_cr.sroa.0.0.off0, label %bb6, label %bb12

bb12:                                             ; preds = %_RNvCs76KHTDODLsn_6kernel8get_byte.exit, %bb10
  %_0.i.le = and i32 %_0.i3.i, 255
  %_10.le = icmp eq i32 %_0.i.le, 13
  %_0.i24.i30 = load volatile i8, ptr inttoptr (i64 65808 to ptr), align 16
  %52 = icmp eq i8 %_0.i24.i30, 0
  br i1 %52, label %_RNvCs76KHTDODLsn_6kernel3say.exit42, label %bb1.i.preheader.i31

bb1.i.preheader.i31:                              ; preds = %bb12, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i37
  %_0.i7.in.i32 = phi i8 [ %_0.i2.i40, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i37 ], [ %_0.i24.i30, %bb12 ]
  %address.sroa.0.06.i33 = phi i32 [ %54, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i37 ], [ 65808, %bb12 ]
  br label %bb1.i.i34

bb1.i.i34:                                        ; preds = %bb1.i.i34, %bb1.i.preheader.i31
  %_0.i1.i.i35 = load volatile i32, ptr inttoptr (i64 150994968 to ptr), align 8
  %_2.i.i36 = and i32 %_0.i1.i.i35, 32
  %53 = icmp eq i32 %_2.i.i36, 0
  br i1 %53, label %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i37, label %bb1.i.i34

_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i37:      ; preds = %bb1.i.i34
  %_0.i7.i38 = zext i8 %_0.i7.in.i32 to i32
  store volatile i32 %_0.i7.i38, ptr inttoptr (i64 150994944 to ptr), align 16777216
  %54 = add i32 %address.sroa.0.06.i33, 1
  %55 = zext i32 %54 to i64
  %_3.i.i39 = inttoptr i64 %55 to ptr
  %_0.i2.i40 = load volatile i8, ptr %_3.i.i39, align 1
  %56 = icmp eq i8 %_0.i2.i40, 0
  br i1 %56, label %_RNvCs76KHTDODLsn_6kernel3say.exit42, label %bb1.i.preheader.i31

_RNvCs76KHTDODLsn_6kernel3say.exit42:             ; preds = %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i37, %bb12
  br i1 %overflow.sroa.0.0.off0.ph, label %bb14, label %bb15

bb15:                                             ; preds = %_RNvCs76KHTDODLsn_6kernel3say.exit42
  %57 = icmp eq i32 %len.sroa.0.0.ph, 0
  br i1 %57, label %bb17, label %bb4.preheader.i

bb4.preheader.i:                                  ; preds = %bb15
  %wide.trip.count.i = zext i32 %len.sroa.0.0.ph to i64
  br label %bb4.i43

bb4.i43:                                          ; preds = %bb6.i46, %bb4.preheader.i
  %indvars.iv.i44 = phi i64 [ 0, %bb4.preheader.i ], [ %indvars.iv.next.i47, %bb6.i46 ]
  %_7.i = add nuw nsw i64 %indvars.iv.i44, 1077940224
  %58 = and i64 %_7.i, 4294967295
  %_3.i.i45 = inttoptr i64 %58 to ptr
  %_0.i25.i = load volatile i8, ptr %_3.i.i45, align 1
  %.not = icmp eq i8 %_0.i25.i, 32
  br i1 %.not, label %bb9.i, label %bb6.i46

bb9.i:                                            ; preds = %bb4.i43
  %59 = trunc nuw i64 %indvars.iv.i44 to i32
  %spec.select.i = add nuw i32 %59, 1
  br label %bb30.i

bb6.i46:                                          ; preds = %bb4.i43
  %indvars.iv.next.i47 = add nuw nsw i64 %indvars.iv.i44, 1
  %exitcond.not.i = icmp eq i64 %indvars.iv.next.i47, %wide.trip.count.i
  br i1 %exitcond.not.i, label %bb2.i.i48, label %bb4.i43

bb1.i.i61:                                        ; preds = %bb4.i.i49
  %indvars.iv.next.i.i = add nuw nsw i64 %indvars.iv.i.i, 1
  %exitcond.not.i.i = icmp eq i64 %indvars.iv.next.i.i, %wide.trip.count.i
  br i1 %exitcond.not.i.i, label %_RNvCs76KHTDODLsn_6kernel9same_word.exit.i, label %bb2.i.i48

bb2.i.i48:                                        ; preds = %bb6.i46, %bb1.i.i61
  %indvars.iv.i.i = phi i64 [ %indvars.iv.next.i.i, %bb1.i.i61 ], [ 0, %bb6.i46 ]
  %_7.i.i = add nuw i64 %indvars.iv.i.i, 65815
  %60 = and i64 %_7.i.i, 4294967295
  %_3.i4.i.i = inttoptr i64 %60 to ptr
  %_0.i11.i.i = load volatile i8, ptr %_3.i4.i.i, align 1
  %61 = icmp eq i8 %_0.i11.i.i, 0
  br i1 %61, label %bb2.i30.i.preheader, label %bb4.i.i49

bb4.i.i49:                                        ; preds = %bb2.i.i48
  %_11.i.i50 = add nuw i64 %indvars.iv.i.i, 1077940224
  %62 = and i64 %_11.i.i50, 4294967295
  %_3.i.i.i = inttoptr i64 %62 to ptr
  %_0.i12.i.i = load volatile i8, ptr %_3.i.i.i, align 1
  %_9.not.i.i = icmp eq i8 %_0.i11.i.i, %_0.i12.i.i
  br i1 %_9.not.i.i, label %bb1.i.i61, label %bb2.i30.i.preheader

_RNvCs76KHTDODLsn_6kernel9same_word.exit.i:       ; preds = %bb1.i.i61
  %_15.i.i = add i32 %len.sroa.0.0.ph, 65815
  %63 = zext i32 %_15.i.i to i64
  %_3.i7.i.i = inttoptr i64 %63 to ptr
  %_0.i10.i.i = load volatile i8, ptr %_3.i7.i.i, align 1
  %64 = icmp eq i8 %_0.i10.i.i, 0
  br i1 %64, label %bb15.i, label %bb2.i30.i.preheader

bb2.i30.i.preheader:                              ; preds = %bb4.i.i49, %bb2.i.i48, %_RNvCs76KHTDODLsn_6kernel9same_word.exit.i
  br label %bb2.i30.i

bb15.i:                                           ; preds = %_RNvCs76KHTDODLsn_6kernel9same_word.exit.i
  %_0.i24.i.i = load volatile i8, ptr inttoptr (i64 65568 to ptr), align 32
  %65 = icmp eq i8 %_0.i24.i.i, 0
  br i1 %65, label %bb17, label %bb1.i.preheader.i.i

bb1.i.preheader.i.i:                              ; preds = %bb15.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i.i
  %_0.i7.in.i.i = phi i8 [ %_0.i2.i.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i.i ], [ %_0.i24.i.i, %bb15.i ]
  %address.sroa.0.06.i.i = phi i32 [ %67, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i.i ], [ 65568, %bb15.i ]
  br label %bb1.i.i.i

bb1.i.i.i:                                        ; preds = %bb1.i.i.i, %bb1.i.preheader.i.i
  %_0.i1.i.i.i = load volatile i32, ptr inttoptr (i64 150994968 to ptr), align 8
  %_2.i.i.i62 = and i32 %_0.i1.i.i.i, 32
  %66 = icmp eq i32 %_2.i.i.i62, 0
  br i1 %66, label %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i.i, label %bb1.i.i.i

_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i.i:      ; preds = %bb1.i.i.i
  %_0.i7.i.i = zext i8 %_0.i7.in.i.i to i32
  store volatile i32 %_0.i7.i.i, ptr inttoptr (i64 150994944 to ptr), align 16777216
  %67 = add i32 %address.sroa.0.06.i.i, 1
  %68 = zext i32 %67 to i64
  %_3.i.i26.i = inttoptr i64 %68 to ptr
  %_0.i2.i.i = load volatile i8, ptr %_3.i.i26.i, align 1
  %69 = icmp eq i8 %_0.i2.i.i, 0
  br i1 %69, label %bb17, label %bb1.i.preheader.i.i

bb1.i41.i:                                        ; preds = %bb4.i35.i
  %indvars.iv.next.i42.i = add nuw nsw i64 %indvars.iv.i31.i, 1
  %exitcond.not.i43.i = icmp eq i64 %indvars.iv.next.i42.i, %wide.trip.count.i
  br i1 %exitcond.not.i43.i, label %_RNvCs76KHTDODLsn_6kernel9same_word.exit48.i, label %bb2.i30.i

bb2.i30.i:                                        ; preds = %bb2.i30.i.preheader, %bb1.i41.i
  %indvars.iv.i31.i = phi i64 [ %indvars.iv.next.i42.i, %bb1.i41.i ], [ 0, %bb2.i30.i.preheader ]
  %_7.i32.i = add nuw i64 %indvars.iv.i31.i, 65820
  %70 = and i64 %_7.i32.i, 4294967295
  %_3.i4.i33.i = inttoptr i64 %70 to ptr
  %_0.i11.i34.i = load volatile i8, ptr %_3.i4.i33.i, align 1
  %71 = icmp eq i8 %_0.i11.i34.i, 0
  br i1 %71, label %bb2.i185.preheader, label %bb4.i35.i

bb4.i35.i:                                        ; preds = %bb2.i30.i
  %_11.i36.i = add nuw i64 %indvars.iv.i31.i, 1077940224
  %72 = and i64 %_11.i36.i, 4294967295
  %_3.i.i37.i = inttoptr i64 %72 to ptr
  %_0.i12.i38.i = load volatile i8, ptr %_3.i.i37.i, align 1
  %_9.not.i39.i = icmp eq i8 %_0.i11.i34.i, %_0.i12.i38.i
  br i1 %_9.not.i39.i, label %bb1.i41.i, label %bb2.i185.preheader

_RNvCs76KHTDODLsn_6kernel9same_word.exit48.i:     ; preds = %bb1.i41.i
  %_15.i45.i = add i32 %len.sroa.0.0.ph, 65820
  %73 = zext i32 %_15.i45.i to i64
  %_3.i7.i46.i = inttoptr i64 %73 to ptr
  %_0.i10.i47.i = load volatile i8, ptr %_3.i7.i46.i, align 1
  %74 = icmp eq i8 %_0.i10.i47.i, 0
  br i1 %74, label %bb21.i, label %bb2.i185.preheader

bb2.i185.preheader:                               ; preds = %bb2.i30.i, %bb4.i35.i, %_RNvCs76KHTDODLsn_6kernel9same_word.exit48.i
  br label %bb2.i185

bb21.i:                                           ; preds = %_RNvCs76KHTDODLsn_6kernel9same_word.exit48.i
  %_0.i24.i49.i = load volatile i8, ptr inttoptr (i64 65656 to ptr), align 8
  %75 = icmp eq i8 %_0.i24.i49.i, 0
  br i1 %75, label %bb17, label %bb1.i.preheader.i50.i

bb1.i.preheader.i50.i:                            ; preds = %bb21.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i56.i
  %_0.i7.in.i51.i = phi i8 [ %_0.i2.i59.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i56.i ], [ %_0.i24.i49.i, %bb21.i ]
  %address.sroa.0.06.i52.i = phi i32 [ %77, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i56.i ], [ 65656, %bb21.i ]
  br label %bb1.i.i53.i

bb1.i.i53.i:                                      ; preds = %bb1.i.i53.i, %bb1.i.preheader.i50.i
  %_0.i1.i.i54.i = load volatile i32, ptr inttoptr (i64 150994968 to ptr), align 8
  %_2.i.i55.i = and i32 %_0.i1.i.i54.i, 32
  %76 = icmp eq i32 %_2.i.i55.i, 0
  br i1 %76, label %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i56.i, label %bb1.i.i53.i

_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i56.i:    ; preds = %bb1.i.i53.i
  %_0.i7.i57.i = zext i8 %_0.i7.in.i51.i to i32
  store volatile i32 %_0.i7.i57.i, ptr inttoptr (i64 150994944 to ptr), align 16777216
  %77 = add i32 %address.sroa.0.06.i52.i, 1
  %78 = zext i32 %77 to i64
  %_3.i.i58.i = inttoptr i64 %78 to ptr
  %_0.i2.i59.i = load volatile i8, ptr %_3.i.i58.i, align 1
  %79 = icmp eq i8 %_0.i2.i59.i, 0
  br i1 %79, label %bb17, label %bb1.i.preheader.i50.i

bb1.i192:                                         ; preds = %bb4.i189
  %indvars.iv.next.i193 = add nuw nsw i64 %indvars.iv.i186, 1
  %exitcond.not.i194 = icmp eq i64 %indvars.iv.next.i193, %wide.trip.count.i
  br i1 %exitcond.not.i194, label %_RNvCs76KHTDODLsn_6kernel9same_word.exit, label %bb2.i185

bb2.i185:                                         ; preds = %bb2.i185.preheader, %bb1.i192
  %indvars.iv.i186 = phi i64 [ %indvars.iv.next.i193, %bb1.i192 ], [ 0, %bb2.i185.preheader ]
  %_7.i187 = add nuw i64 %indvars.iv.i186, 65845
  %80 = and i64 %_7.i187, 4294967295
  %_3.i4.i = inttoptr i64 %80 to ptr
  %_0.i11.i188 = load volatile i8, ptr %_3.i4.i, align 1
  %81 = icmp eq i8 %_0.i11.i188, 0
  br i1 %81, label %bb30.i, label %bb4.i189

bb4.i189:                                         ; preds = %bb2.i185
  %_11.i = add nuw i64 %indvars.iv.i186, 1077940224
  %82 = and i64 %_11.i, 4294967295
  %_3.i.i190 = inttoptr i64 %82 to ptr
  %_0.i12.i191 = load volatile i8, ptr %_3.i.i190, align 1
  %_9.not.i = icmp eq i8 %_0.i11.i188, %_0.i12.i191
  br i1 %_9.not.i, label %bb1.i192, label %bb30.i

_RNvCs76KHTDODLsn_6kernel9same_word.exit:         ; preds = %bb1.i192
  %_15.i = add i32 %len.sroa.0.0.ph, 65845
  %83 = zext i32 %_15.i to i64
  %_3.i7.i = inttoptr i64 %83 to ptr
  %_0.i10.i196 = load volatile i8, ptr %_3.i7.i, align 1
  %84 = icmp eq i8 %_0.i10.i196, 0
  br i1 %84, label %bb27.i, label %bb30.i

bb30.i:                                           ; preds = %bb2.i185, %bb4.i189, %bb9.i, %_RNvCs76KHTDODLsn_6kernel9same_word.exit
  %spec.select294.i = phi i32 [ %spec.select.i, %bb9.i ], [ %len.sroa.0.0.ph, %_RNvCs76KHTDODLsn_6kernel9same_word.exit ], [ %len.sroa.0.0.ph, %bb4.i189 ], [ %len.sroa.0.0.ph, %bb2.i185 ]
  %word.sroa.0.0.lcssa290.i = phi i32 [ %59, %bb9.i ], [ %len.sroa.0.0.ph, %_RNvCs76KHTDODLsn_6kernel9same_word.exit ], [ %len.sroa.0.0.ph, %bb4.i189 ], [ %len.sroa.0.0.ph, %bb2.i185 ]
  %_413.not.i61.i = icmp eq i32 %word.sroa.0.0.lcssa290.i, 0
  br i1 %_413.not.i61.i, label %_RNvCs76KHTDODLsn_6kernel9same_word.exit82.i, label %bb2.preheader.i62.i

bb2.preheader.i62.i:                              ; preds = %bb30.i
  %wide.trip.count.i63.i = zext i32 %word.sroa.0.0.lcssa290.i to i64
  br label %bb2.i64.i

bb1.i75.i:                                        ; preds = %bb4.i69.i
  %indvars.iv.next.i76.i = add nuw nsw i64 %indvars.iv.i65.i, 1
  %exitcond.not.i77.i = icmp eq i64 %indvars.iv.next.i76.i, %wide.trip.count.i63.i
  br i1 %exitcond.not.i77.i, label %_RNvCs76KHTDODLsn_6kernel9same_word.exit82.i, label %bb2.i64.i

bb2.i64.i:                                        ; preds = %bb1.i75.i, %bb2.preheader.i62.i
  %indvars.iv.i65.i = phi i64 [ 0, %bb2.preheader.i62.i ], [ %indvars.iv.next.i76.i, %bb1.i75.i ]
  %_7.i66.i = add nuw nsw i64 %indvars.iv.i65.i, 65825
  %85 = and i64 %_7.i66.i, 4294967295
  %_3.i4.i67.i = inttoptr i64 %85 to ptr
  %_0.i11.i68.i = load volatile i8, ptr %_3.i4.i67.i, align 1
  %86 = icmp eq i8 %_0.i11.i68.i, 0
  br i1 %86, label %bb34.i, label %bb4.i69.i

bb4.i69.i:                                        ; preds = %bb2.i64.i
  %_11.i70.i = add nuw nsw i64 %indvars.iv.i65.i, 1077940224
  %87 = and i64 %_11.i70.i, 4294967295
  %_3.i.i71.i = inttoptr i64 %87 to ptr
  %_0.i12.i72.i = load volatile i8, ptr %_3.i.i71.i, align 1
  %_9.not.i73.i = icmp eq i8 %_0.i11.i68.i, %_0.i12.i72.i
  br i1 %_9.not.i73.i, label %bb1.i75.i, label %bb34.i

_RNvCs76KHTDODLsn_6kernel9same_word.exit82.i:     ; preds = %bb1.i75.i, %bb30.i
  %_15.i79.i = add i32 %word.sroa.0.0.lcssa290.i, 65825
  %88 = zext i32 %_15.i79.i to i64
  %_3.i7.i80.i = inttoptr i64 %88 to ptr
  %_0.i10.i81.i = load volatile i8, ptr %_3.i7.i80.i, align 1
  %89 = icmp eq i8 %_0.i10.i81.i, 0
  br i1 %89, label %bb32.i, label %bb34.i

bb27.i:                                           ; preds = %_RNvCs76KHTDODLsn_6kernel9same_word.exit
  %_0.i10.i.i.i125 = load volatile i8, ptr inttoptr (i64 1073741824 to ptr), align 1073741824
  %_0.i9.i.i.i = zext i8 %_0.i10.i.i.i125 to i32
  %_4.i.i.i126 = shl nuw i32 %_0.i9.i.i.i, 24
  %_0.i11.i.i.i127 = load volatile i8, ptr inttoptr (i64 1073741825 to ptr), align 1
  %_0.i6.i.i.i = zext i8 %_0.i11.i.i.i127 to i32
  %_6.i.i.i = shl nuw nsw i32 %_0.i6.i.i.i, 16
  %_3.i84.i.i = or disjoint i32 %_6.i.i.i, %_4.i.i.i126
  %_0.i12.i.i.i128 = load volatile i8, ptr inttoptr (i64 1073741826 to ptr), align 2
  %_0.i3.i.i.i129 = zext i8 %_0.i12.i.i.i128 to i32
  %_9.i.i.i = shl nuw nsw i32 %_0.i3.i.i.i129, 8
  %_2.i85.i.i = or disjoint i32 %_3.i84.i.i, %_9.i.i.i
  %_0.i13.i.i.i = load volatile i8, ptr inttoptr (i64 1073741827 to ptr), align 1
  %_0.i.i.i.i = zext i8 %_0.i13.i.i.i to i32
  %_0.i86.i.i = or disjoint i32 %_2.i85.i.i, %_0.i.i.i.i
  %90 = icmp eq i32 %_0.i86.i.i, -804389139
  br i1 %90, label %bb3.i.i, label %bb2.i130

bb3.i.i:                                          ; preds = %bb27.i
  %_0.i10.i87.i.i = load volatile i8, ptr inttoptr (i64 1073741828 to ptr), align 4
  %_0.i9.i88.i.i = zext i8 %_0.i10.i87.i.i to i32
  %_4.i89.i.i = shl nuw i32 %_0.i9.i88.i.i, 24
  %_0.i11.i90.i.i = load volatile i8, ptr inttoptr (i64 1073741829 to ptr), align 1
  %_0.i6.i91.i.i = zext i8 %_0.i11.i90.i.i to i32
  %_6.i92.i.i = shl nuw nsw i32 %_0.i6.i91.i.i, 16
  %_3.i93.i.i = or disjoint i32 %_6.i92.i.i, %_4.i89.i.i
  %_0.i12.i94.i.i = load volatile i8, ptr inttoptr (i64 1073741830 to ptr), align 2
  %_0.i3.i95.i.i = zext i8 %_0.i12.i94.i.i to i32
  %_9.i96.i.i = shl nuw nsw i32 %_0.i3.i95.i.i, 8
  %_2.i97.i.i = or disjoint i32 %_3.i93.i.i, %_9.i96.i.i
  %_0.i13.i98.i.i = load volatile i8, ptr inttoptr (i64 1073741831 to ptr), align 1
  %_0.i.i99.i.i = zext i8 %_0.i13.i98.i.i to i32
  %_0.i100.i.i = or disjoint i32 %_2.i97.i.i, %_0.i.i99.i.i
  %_0.i10.i101.i.i = load volatile i8, ptr inttoptr (i64 1073741832 to ptr), align 8
  %_0.i9.i102.i.i = zext i8 %_0.i10.i101.i.i to i32
  %_4.i103.i.i = shl nuw i32 %_0.i9.i102.i.i, 24
  %_0.i11.i104.i.i = load volatile i8, ptr inttoptr (i64 1073741833 to ptr), align 1
  %_0.i6.i105.i.i = zext i8 %_0.i11.i104.i.i to i32
  %_6.i106.i.i = shl nuw nsw i32 %_0.i6.i105.i.i, 16
  %_3.i107.i.i = or disjoint i32 %_6.i106.i.i, %_4.i103.i.i
  %_0.i12.i108.i.i = load volatile i8, ptr inttoptr (i64 1073741834 to ptr), align 2
  %_0.i3.i109.i.i = zext i8 %_0.i12.i108.i.i to i32
  %_9.i110.i.i = shl nuw nsw i32 %_0.i3.i109.i.i, 8
  %_2.i111.i.i = or disjoint i32 %_3.i107.i.i, %_9.i110.i.i
  %_0.i13.i112.i.i = load volatile i8, ptr inttoptr (i64 1073741835 to ptr), align 1
  %_0.i.i113.i.i = zext i8 %_0.i13.i112.i.i to i32
  %_0.i114.i.i = or disjoint i32 %_2.i111.i.i, %_0.i.i113.i.i
  %_0.i10.i115.i.i = load volatile i8, ptr inttoptr (i64 1073741836 to ptr), align 4
  %_0.i9.i116.i.i = zext i8 %_0.i10.i115.i.i to i32
  %_4.i117.i.i = shl nuw i32 %_0.i9.i116.i.i, 24
  %_0.i11.i118.i.i = load volatile i8, ptr inttoptr (i64 1073741837 to ptr), align 1
  %_0.i6.i119.i.i = zext i8 %_0.i11.i118.i.i to i32
  %_6.i120.i.i = shl nuw nsw i32 %_0.i6.i119.i.i, 16
  %_3.i121.i.i = or disjoint i32 %_6.i120.i.i, %_4.i117.i.i
  %_0.i12.i122.i.i = load volatile i8, ptr inttoptr (i64 1073741838 to ptr), align 2
  %_0.i3.i123.i.i = zext i8 %_0.i12.i122.i.i to i32
  %_9.i124.i.i = shl nuw nsw i32 %_0.i3.i123.i.i, 8
  %_2.i125.i.i = or disjoint i32 %_3.i121.i.i, %_9.i124.i.i
  %_0.i13.i126.i.i = load volatile i8, ptr inttoptr (i64 1073741839 to ptr), align 1
  %_0.i.i127.i.i = zext i8 %_0.i13.i126.i.i to i32
  %_0.i128.i.i = or disjoint i32 %_2.i125.i.i, %_0.i.i127.i.i
  %_0.i10.i129.i.i = load volatile i8, ptr inttoptr (i64 1073741856 to ptr), align 32
  %_0.i9.i130.i.i = zext i8 %_0.i10.i129.i.i to i32
  %_4.i131.i.i = shl nuw i32 %_0.i9.i130.i.i, 24
  %_0.i11.i132.i.i = load volatile i8, ptr inttoptr (i64 1073741857 to ptr), align 1
  %_0.i6.i133.i.i = zext i8 %_0.i11.i132.i.i to i32
  %_6.i134.i.i = shl nuw nsw i32 %_0.i6.i133.i.i, 16
  %_3.i135.i.i = or disjoint i32 %_6.i134.i.i, %_4.i131.i.i
  %_0.i12.i136.i.i = load volatile i8, ptr inttoptr (i64 1073741858 to ptr), align 2
  %_0.i3.i137.i.i = zext i8 %_0.i12.i136.i.i to i32
  %_9.i138.i.i = shl nuw nsw i32 %_0.i3.i137.i.i, 8
  %_2.i139.i.i = or disjoint i32 %_3.i135.i.i, %_9.i138.i.i
  %_0.i13.i140.i.i = load volatile i8, ptr inttoptr (i64 1073741859 to ptr), align 1
  %_0.i.i141.i.i = zext i8 %_0.i13.i140.i.i to i32
  %_0.i142.i.i = or disjoint i32 %_2.i139.i.i, %_0.i.i141.i.i
  %_0.i10.i143.i.i = load volatile i8, ptr inttoptr (i64 1073741860 to ptr), align 4
  %_0.i9.i144.i.i = zext i8 %_0.i10.i143.i.i to i32
  %_4.i145.i.i = shl nuw i32 %_0.i9.i144.i.i, 24
  %_0.i11.i146.i.i = load volatile i8, ptr inttoptr (i64 1073741861 to ptr), align 1
  %_0.i6.i147.i.i = zext i8 %_0.i11.i146.i.i to i32
  %_6.i148.i.i = shl nuw nsw i32 %_0.i6.i147.i.i, 16
  %_3.i149.i.i = or disjoint i32 %_6.i148.i.i, %_4.i145.i.i
  %_0.i12.i150.i.i = load volatile i8, ptr inttoptr (i64 1073741862 to ptr), align 2
  %_0.i3.i151.i.i = zext i8 %_0.i12.i150.i.i to i32
  %_9.i152.i.i = shl nuw nsw i32 %_0.i3.i151.i.i, 8
  %_2.i153.i.i = or disjoint i32 %_3.i149.i.i, %_9.i152.i.i
  %_0.i13.i154.i.i = load volatile i8, ptr inttoptr (i64 1073741863 to ptr), align 1
  %_0.i.i155.i.i = zext i8 %_0.i13.i154.i.i to i32
  %_0.i156.i.i = or disjoint i32 %_2.i153.i.i, %_0.i.i155.i.i
  %91 = add i32 %_0.i100.i.i, -2097153
  %or.cond.i.i141 = icmp ult i32 %91, -2097113
  br i1 %or.cond.i.i141, label %bb2.i130, label %bb10.i.i142

bb10.i.i142:                                      ; preds = %bb3.i.i
  %_0.i10.i157.i.i = load volatile i8, ptr inttoptr (i64 1073741844 to ptr), align 4
  %_0.i9.i158.i.i = zext i8 %_0.i10.i157.i.i to i32
  %_4.i159.i.i = shl nuw i32 %_0.i9.i158.i.i, 24
  %_0.i11.i160.i.i = load volatile i8, ptr inttoptr (i64 1073741845 to ptr), align 1
  %_0.i6.i161.i.i = zext i8 %_0.i11.i160.i.i to i32
  %_6.i162.i.i = shl nuw nsw i32 %_0.i6.i161.i.i, 16
  %_3.i163.i.i = or disjoint i32 %_6.i162.i.i, %_4.i159.i.i
  %_0.i12.i164.i.i = load volatile i8, ptr inttoptr (i64 1073741846 to ptr), align 2
  %_0.i3.i165.i.i = zext i8 %_0.i12.i164.i.i to i32
  %_9.i166.i.i = shl nuw nsw i32 %_0.i3.i165.i.i, 8
  %_2.i167.i.i = or disjoint i32 %_3.i163.i.i, %_9.i166.i.i
  %_0.i13.i168.i.i = load volatile i8, ptr inttoptr (i64 1073741847 to ptr), align 1
  %_0.i.i169.i.i = zext i8 %_0.i13.i168.i.i to i32
  %_0.i170.i.i = or disjoint i32 %_2.i167.i.i, %_0.i.i169.i.i
  %_9.i.i = icmp ult i32 %_0.i170.i.i, 17
  br i1 %_9.i.i, label %bb2.i130, label %bb13.i.i143

bb13.i.i143:                                      ; preds = %bb10.i.i142
  %_0.i10.i171.i.i = load volatile i8, ptr inttoptr (i64 1073741848 to ptr), align 8
  %_0.i9.i172.i.i = zext i8 %_0.i10.i171.i.i to i32
  %_4.i173.i.i = shl nuw i32 %_0.i9.i172.i.i, 24
  %_0.i11.i174.i.i = load volatile i8, ptr inttoptr (i64 1073741849 to ptr), align 1
  %_0.i6.i175.i.i = zext i8 %_0.i11.i174.i.i to i32
  %_6.i176.i.i = shl nuw nsw i32 %_0.i6.i175.i.i, 16
  %_3.i177.i.i = or disjoint i32 %_6.i176.i.i, %_4.i173.i.i
  %_0.i12.i178.i.i = load volatile i8, ptr inttoptr (i64 1073741850 to ptr), align 2
  %_0.i3.i179.i.i = zext i8 %_0.i12.i178.i.i to i32
  %_9.i180.i.i = shl nuw nsw i32 %_0.i3.i179.i.i, 8
  %_2.i181.i.i = or disjoint i32 %_3.i177.i.i, %_9.i180.i.i
  %_0.i13.i182.i.i = load volatile i8, ptr inttoptr (i64 1073741851 to ptr), align 1
  %_0.i.i183.i.i = zext i8 %_0.i13.i182.i.i to i32
  %_0.i184.i.i = or disjoint i32 %_2.i181.i.i, %_0.i.i183.i.i
  %_11.i.i144 = icmp ugt i32 %_0.i184.i.i, 17
  br i1 %_11.i.i144, label %bb2.i130, label %bb17.i.i145

bb17.i.i145:                                      ; preds = %bb13.i.i143
  %_13.i.i146 = icmp ult i32 %_0.i114.i.i, 40
  %_14.i.i = icmp ugt i32 %_0.i114.i.i, %_0.i100.i.i
  %or.cond1.not62.not64.i.i = or i1 %_13.i.i146, %_14.i.i
  %_15.i.i147 = and i32 %_0.i.i113.i.i, 3
  %92 = icmp ne i32 %_15.i.i147, 0
  %or.cond3.not63.i.i = or i1 %92, %or.cond1.not62.not64.i.i
  %_17.i.i148 = sub i32 %_0.i100.i.i, %_0.i114.i.i
  %_16.i.i = icmp ugt i32 %_0.i156.i.i, %_17.i.i148
  %or.cond4.i.i = or i1 %or.cond3.not63.i.i, %_16.i.i
  br i1 %or.cond4.i.i, label %bb2.i130, label %bb23.i.i

bb23.i.i:                                         ; preds = %bb17.i.i145
  %_18.i.i149 = icmp ult i32 %_0.i128.i.i, 40
  %_19.i.i = icmp ugt i32 %_0.i128.i.i, %_0.i100.i.i
  %or.cond2.i.i150 = or i1 %_18.i.i149, %_19.i.i
  %_21.i.i151 = sub i32 %_0.i100.i.i, %_0.i128.i.i
  %_20.i.i = icmp ugt i32 %_0.i142.i.i, %_21.i.i151
  %or.cond5.i.i = or i1 %or.cond2.i.i150, %_20.i.i
  br i1 %or.cond5.i.i, label %bb2.i130, label %bb27.i.i152

bb27.i.i152:                                      ; preds = %bb23.i.i
  %_23.i.i153 = add i32 %_0.i142.i.i, %_0.i128.i.i
  %_22.i.i = icmp ult i32 %_0.i114.i.i, %_23.i.i153
  %_25.i.i = add i32 %_0.i156.i.i, %_0.i114.i.i
  %_24.i.i154 = icmp ult i32 %_0.i128.i.i, %_25.i.i
  %or.cond6.i.i = and i1 %_22.i.i, %_24.i.i154
  br i1 %or.cond6.i.i, label %bb2.i130, label %bb33.i.i155

bb33.i.i155:                                      ; preds = %bb27.i.i152
  %93 = add nuw nsw i32 %_0.i114.i.i, 1073741824
  %limit.i.i = add i32 %_0.i156.i.i, %93
  %_29.i.i = add nuw nsw i32 %_0.i128.i.i, 1073741824
  %string_end.i.i = add i32 %_0.i142.i.i, %_29.i.i
  %_32.not460.i.i = icmp ule i32 %93, %limit.i.i
  %_34461.i.i = icmp ugt i32 %_0.i156.i.i, 3
  %or.cond79462.i.i = and i1 %_34461.i.i, %_32.not460.i.i
  br i1 %or.cond79462.i.i, label %bb36.preheader.i.i, label %bb2.i130

bb36.preheader.i.i:                               ; preds = %bb33.i.i155
  %94 = zext i32 %limit.i.i to i64
  br label %bb36.i.i156

bb36.i.i156:                                      ; preds = %bb145.i.i, %bb36.preheader.i.i
  %result.sroa.0.0469.i.i = phi i32 [ %result.sroa.0.1.i.i, %bb145.i.i ], [ 0, %bb36.preheader.i.i ]
  %p.sroa.0.0468.i.i = phi i32 [ %p.sroa.0.2.i.i, %bb145.i.i ], [ %93, %bb36.preheader.i.i ]
  %depth.sroa.0.0467.i.i = phi i32 [ %depth.sroa.0.1.i.i, %bb145.i.i ], [ 0, %bb36.preheader.i.i ]
  %root_seen.sroa.0.0.off0466.i.i = phi i1 [ %root_seen.sroa.0.2.off0.i.i, %bb145.i.i ], [ false, %bb36.preheader.i.i ]
  %memory.sroa.0.0.off0465.i.i = phi i1 [ %memory.sroa.0.2.off0.i.i, %bb145.i.i ], [ false, %bb36.preheader.i.i ]
  %address_cells.sroa.0.0464.i.i = phi i32 [ %address_cells.sroa.0.1.i.i, %bb145.i.i ], [ 2, %bb36.preheader.i.i ]
  %size_cells.sroa.0.0463.i.i = phi i32 [ %size_cells.sroa.0.1.i.i, %bb145.i.i ], [ 1, %bb36.preheader.i.i ]
  %95 = zext i32 %p.sroa.0.0468.i.i to i64
  %_3.i7.i.i.i157 = inttoptr i64 %95 to ptr
  %_0.i10.i185.i.i = load volatile i8, ptr %_3.i7.i.i.i157, align 1
  %_0.i9.i186.i.i = zext i8 %_0.i10.i185.i.i to i32
  %_4.i187.i.i = shl nuw i32 %_0.i9.i186.i.i, 24
  %_8.i.i.i158 = add i32 %p.sroa.0.0468.i.i, 1
  %96 = zext i32 %_8.i.i.i158 to i64
  %_3.i4.i.i.i159 = inttoptr i64 %96 to ptr
  %_0.i11.i188.i.i = load volatile i8, ptr %_3.i4.i.i.i159, align 1
  %_0.i6.i189.i.i = zext i8 %_0.i11.i188.i.i to i32
  %_6.i190.i.i = shl nuw nsw i32 %_0.i6.i189.i.i, 16
  %_3.i191.i.i = or disjoint i32 %_6.i190.i.i, %_4.i187.i.i
  %_11.i.i.i160 = add i32 %p.sroa.0.0468.i.i, 2
  %97 = zext i32 %_11.i.i.i160 to i64
  %_3.i1.i.i.i = inttoptr i64 %97 to ptr
  %_0.i12.i192.i.i = load volatile i8, ptr %_3.i1.i.i.i, align 1
  %_0.i3.i193.i.i = zext i8 %_0.i12.i192.i.i to i32
  %_9.i194.i.i = shl nuw nsw i32 %_0.i3.i193.i.i, 8
  %_2.i195.i.i = or disjoint i32 %_3.i191.i.i, %_9.i194.i.i
  %_13.i.i.i = add i32 %p.sroa.0.0468.i.i, 3
  %98 = zext i32 %_13.i.i.i to i64
  %_3.i.i.i.i161 = inttoptr i64 %98 to ptr
  %_0.i13.i196.i.i = load volatile i8, ptr %_3.i.i.i.i161, align 1
  %_0.i.i197.i.i = zext i8 %_0.i13.i196.i.i to i32
  %_0.i198.i.i = or disjoint i32 %_2.i195.i.i, %_0.i.i197.i.i
  %99 = add i32 %p.sroa.0.0468.i.i, 4
  switch i32 %_0.i198.i.i, label %bb2.i130 [
    i32 1, label %bb38.i.i
    i32 2, label %bb66.i.i169
    i32 3, label %bb73.i.i166
    i32 9, label %bb135.i.i
    i32 4, label %bb145.i.i
  ]

bb38.i.i:                                         ; preds = %bb36.i.i156
  switch i32 %depth.sroa.0.0467.i.i, label %bb52.i.i171 [
    i32 0, label %bb39.i.i
    i32 1, label %bb48.i.i
  ]

bb39.i.i:                                         ; preds = %bb38.i.i
  %_41.i.i183 = icmp uge i32 %99, %limit.i.i
  %or.cond7.i.i = or i1 %root_seen.sroa.0.0.off0466.i.i, %_41.i.i183
  br i1 %or.cond7.i.i, label %bb2.i130, label %bb42.i.i

bb42.i.i:                                         ; preds = %bb39.i.i
  %100 = zext i32 %99 to i64
  %_3.i81.i.i = inttoptr i64 %100 to ptr
  %_0.i199.i.i = load volatile i8, ptr %_3.i81.i.i, align 1
  %101 = icmp eq i8 %_0.i199.i.i, 0
  br i1 %101, label %bb52.i.i171, label %bb2.i130

bb52.i.i171:                                      ; preds = %bb13.i.i.i, %bb11.i.i.i, %bb5.i.i.i, %bb48.i.i, %bb42.i.i, %bb38.i.i
  %memory.sroa.0.1.off0.i.i = phi i1 [ %memory.sroa.0.0.off0465.i.i, %bb38.i.i ], [ %memory.sroa.0.0.off0465.i.i, %bb42.i.i ], [ %spec.select437.i.i, %bb5.i.i.i ], [ false, %bb48.i.i ], [ false, %bb11.i.i.i ], [ false, %bb13.i.i.i ]
  %root_seen.sroa.0.1.off0.i.i = phi i1 [ %root_seen.sroa.0.0.off0466.i.i, %bb38.i.i ], [ true, %bb42.i.i ], [ %root_seen.sroa.0.0.off0466.i.i, %bb5.i.i.i ], [ %root_seen.sroa.0.0.off0466.i.i, %bb48.i.i ], [ %root_seen.sroa.0.0.off0466.i.i, %bb11.i.i.i ], [ %root_seen.sroa.0.0.off0466.i.i, %bb13.i.i.i ]
  %_48456.i.i = icmp ult i32 %99, %limit.i.i
  br i1 %_48456.i.i, label %bb54.preheader.i.i, label %bb59.i.i

bb54.preheader.i.i:                               ; preds = %bb52.i.i171
  %102 = zext i32 %99 to i64
  br label %bb54.i.i

bb48.i.i:                                         ; preds = %bb38.i.i
  %_510.i.i.i = icmp ult i32 %99, %limit.i.i
  br i1 %_510.i.i.i, label %bb2.preheader.i.i.i178, label %bb52.i.i171

bb2.preheader.i.i.i178:                           ; preds = %bb48.i.i
  %103 = zext i32 %99 to i64
  br label %bb2.i.i.i179

bb2.i.i.i179:                                     ; preds = %bb13.i.i.i, %bb2.preheader.i.i.i178
  %indvars.iv.i.i.i180 = phi i64 [ %103, %bb2.preheader.i.i.i178 ], [ %indvars.iv.next.i.i.i181, %bb13.i.i.i ]
  %name.sroa.0.011.i.i.i = phi i32 [ 65849, %bb2.preheader.i.i.i178 ], [ %107, %bb13.i.i.i ]
  %_3.i5.i.i.i = inttoptr i64 %indvars.iv.i.i.i180 to ptr
  %_0.i8.i.i.i = load volatile i8, ptr %_3.i5.i.i.i, align 1
  %104 = zext i32 %name.sroa.0.011.i.i.i to i64
  %_3.i.i200.i.i = inttoptr i64 %104 to ptr
  %_0.i9.i201.i.i = load volatile i8, ptr %_3.i.i200.i.i, align 1
  %105 = icmp eq i8 %_0.i9.i201.i.i, 0
  br i1 %105, label %bb5.i.i.i, label %bb11.i.i.i

bb5.i.i.i:                                        ; preds = %bb2.i.i.i179
  %106 = and i8 %_0.i8.i.i.i, -65
  %spec.select437.i.i = icmp eq i8 %106, 0
  br label %bb52.i.i171

bb11.i.i.i:                                       ; preds = %bb2.i.i.i179
  %_11.not.i.i.i = icmp eq i8 %_0.i8.i.i.i, %_0.i9.i201.i.i
  br i1 %_11.not.i.i.i, label %bb13.i.i.i, label %bb52.i.i171

bb13.i.i.i:                                       ; preds = %bb11.i.i.i
  %107 = add i32 %name.sroa.0.011.i.i.i, 1
  %indvars.iv.next.i.i.i181 = add nuw nsw i64 %indvars.iv.i.i.i180, 1
  %lftr.wideiv.i.i.i = trunc i64 %indvars.iv.next.i.i.i181 to i32
  %exitcond.not.i.i.i182 = icmp eq i32 %limit.i.i, %lftr.wideiv.i.i.i
  br i1 %exitcond.not.i.i.i182, label %bb52.i.i171, label %bb2.i.i.i179

bb54.i.i:                                         ; preds = %bb56.i.i, %bb54.preheader.i.i
  %indvars.iv.i.i174 = phi i64 [ %102, %bb54.preheader.i.i ], [ %indvars.iv.next.i.i176, %bb56.i.i ]
  %_3.i.i.i175 = inttoptr i64 %indvars.iv.i.i174 to ptr
  %_0.i202.i.i = load volatile i8, ptr %_3.i.i.i175, align 1
  %108 = icmp eq i8 %_0.i202.i.i, 0
  br i1 %108, label %bb59.loopexit.i.i, label %bb56.i.i

bb59.loopexit.i.i:                                ; preds = %bb56.i.i, %bb54.i.i
  %p.sroa.0.1.lcssa.ph.in.i.i = phi i64 [ %94, %bb56.i.i ], [ %indvars.iv.i.i174, %bb54.i.i ]
  %p.sroa.0.1.lcssa.ph.i.i = trunc i64 %p.sroa.0.1.lcssa.ph.in.i.i to i32
  br label %bb59.i.i

bb59.i.i:                                         ; preds = %bb59.loopexit.i.i, %bb52.i.i171
  %p.sroa.0.1.lcssa.i.i = phi i32 [ %99, %bb52.i.i171 ], [ %p.sroa.0.1.lcssa.ph.i.i, %bb59.loopexit.i.i ]
  %_53.i.i172 = icmp uge i32 %p.sroa.0.1.lcssa.i.i, %limit.i.i
  %109 = icmp eq i32 %depth.sroa.0.0467.i.i, 64
  %or.cond8.i.i = select i1 %_53.i.i172, i1 true, i1 %109
  br i1 %or.cond8.i.i, label %bb2.i130, label %bb63.i.i173

bb56.i.i:                                         ; preds = %bb54.i.i
  %indvars.iv.next.i.i176 = add nuw nsw i64 %indvars.iv.i.i174, 1
  %exitcond.not.i.i177 = icmp eq i64 %indvars.iv.next.i.i176, %94
  br i1 %exitcond.not.i.i177, label %bb59.loopexit.i.i, label %bb54.i.i

bb63.i.i173:                                      ; preds = %bb59.i.i
  %110 = and i32 %p.sroa.0.1.lcssa.i.i, -4
  %111 = add i32 %110, 4
  %112 = add i32 %depth.sroa.0.0467.i.i, 1
  br label %bb145.i.i

bb145.i.i:                                        ; preds = %bb133.i.i, %bb71.i.i, %bb63.i.i173, %bb36.i.i156
  %size_cells.sroa.0.1.i.i = phi i32 [ %size_cells.sroa.0.0463.i.i, %bb63.i.i173 ], [ %size_cells.sroa.0.0463.i.i, %bb71.i.i ], [ %size_cells.sroa.0.2435.i.i, %bb133.i.i ], [ %size_cells.sroa.0.0463.i.i, %bb36.i.i156 ]
  %address_cells.sroa.0.1.i.i = phi i32 [ %address_cells.sroa.0.0464.i.i, %bb63.i.i173 ], [ %address_cells.sroa.0.0464.i.i, %bb71.i.i ], [ %address_cells.sroa.0.2436.i.i, %bb133.i.i ], [ %address_cells.sroa.0.0464.i.i, %bb36.i.i156 ]
  %memory.sroa.0.2.off0.i.i = phi i1 [ %memory.sroa.0.1.off0.i.i, %bb63.i.i173 ], [ %memory.sroa.0.3.off0.i.i, %bb71.i.i ], [ %memory.sroa.0.0.off0465.i.i, %bb133.i.i ], [ %memory.sroa.0.0.off0465.i.i, %bb36.i.i156 ]
  %root_seen.sroa.0.2.off0.i.i = phi i1 [ %root_seen.sroa.0.1.off0.i.i, %bb63.i.i173 ], [ %root_seen.sroa.0.0.off0466.i.i, %bb71.i.i ], [ %root_seen.sroa.0.0.off0466.i.i, %bb133.i.i ], [ %root_seen.sroa.0.0.off0466.i.i, %bb36.i.i156 ]
  %depth.sroa.0.1.i.i = phi i32 [ %112, %bb63.i.i173 ], [ %113, %bb71.i.i ], [ %depth.sroa.0.0467.i.i, %bb133.i.i ], [ %depth.sroa.0.0467.i.i, %bb36.i.i156 ]
  %p.sroa.0.2.i.i = phi i32 [ %111, %bb63.i.i173 ], [ %99, %bb71.i.i ], [ %144, %bb133.i.i ], [ %99, %bb36.i.i156 ]
  %result.sroa.0.1.i.i = phi i32 [ %result.sroa.0.0469.i.i, %bb63.i.i173 ], [ %result.sroa.0.0469.i.i, %bb71.i.i ], [ %result.sroa.0.2.i.i, %bb133.i.i ], [ %result.sroa.0.0469.i.i, %bb36.i.i156 ]
  %_32.not.i.i = icmp ule i32 %p.sroa.0.2.i.i, %limit.i.i
  %_35.i.i = sub nuw i32 %limit.i.i, %p.sroa.0.2.i.i
  %_34.i.i162 = icmp ugt i32 %_35.i.i, 3
  %or.cond79.i.i = select i1 %_32.not.i.i, i1 %_34.i.i162, i1 false
  br i1 %or.cond79.i.i, label %bb36.i.i156, label %bb2.i130

bb66.i.i169:                                      ; preds = %bb36.i.i156
  switch i32 %depth.sroa.0.0467.i.i, label %bb71.i.i [
    i32 0, label %bb2.i130
    i32 2, label %bb69.i.i170
  ]

bb69.i.i170:                                      ; preds = %bb66.i.i169
  br label %bb71.i.i

bb71.i.i:                                         ; preds = %bb69.i.i170, %bb66.i.i169
  %memory.sroa.0.3.off0.i.i = phi i1 [ false, %bb69.i.i170 ], [ %memory.sroa.0.0.off0465.i.i, %bb66.i.i169 ]
  %113 = add i32 %depth.sroa.0.0467.i.i, -1
  br label %bb145.i.i

bb73.i.i166:                                      ; preds = %bb36.i.i156
  %114 = icmp eq i32 %depth.sroa.0.0467.i.i, 0
  %_63.i.i167 = sub i32 %limit.i.i, %99
  %_62.i.i = icmp ult i32 %_63.i.i167, 8
  %or.cond80.i.i = or i1 %114, %_62.i.i
  br i1 %or.cond80.i.i, label %bb2.i130, label %bb78.i.i

bb78.i.i:                                         ; preds = %bb73.i.i166
  %115 = zext i32 %99 to i64
  %_3.i7.i203.i.i = inttoptr i64 %115 to ptr
  %_0.i10.i204.i.i = load volatile i8, ptr %_3.i7.i203.i.i, align 1
  %_0.i9.i205.i.i = zext i8 %_0.i10.i204.i.i to i32
  %_4.i206.i.i = shl nuw i32 %_0.i9.i205.i.i, 24
  %_8.i207.i.i = add i32 %p.sroa.0.0468.i.i, 5
  %116 = zext i32 %_8.i207.i.i to i64
  %_3.i4.i208.i.i = inttoptr i64 %116 to ptr
  %_0.i11.i209.i.i = load volatile i8, ptr %_3.i4.i208.i.i, align 1
  %_0.i6.i210.i.i = zext i8 %_0.i11.i209.i.i to i32
  %_6.i211.i.i = shl nuw nsw i32 %_0.i6.i210.i.i, 16
  %_3.i212.i.i = or disjoint i32 %_6.i211.i.i, %_4.i206.i.i
  %_11.i213.i.i = add i32 %p.sroa.0.0468.i.i, 6
  %117 = zext i32 %_11.i213.i.i to i64
  %_3.i1.i214.i.i = inttoptr i64 %117 to ptr
  %_0.i12.i215.i.i = load volatile i8, ptr %_3.i1.i214.i.i, align 1
  %_0.i3.i216.i.i = zext i8 %_0.i12.i215.i.i to i32
  %_9.i217.i.i = shl nuw nsw i32 %_0.i3.i216.i.i, 8
  %_2.i.i.i168 = or disjoint i32 %_3.i212.i.i, %_9.i217.i.i
  %_13.i218.i.i = add i32 %p.sroa.0.0468.i.i, 7
  %118 = zext i32 %_13.i218.i.i to i64
  %_3.i.i219.i.i = inttoptr i64 %118 to ptr
  %_0.i13.i220.i.i = load volatile i8, ptr %_3.i.i219.i.i, align 1
  %_0.i.i221.i.i = zext i8 %_0.i13.i220.i.i to i32
  %_0.i222.i.i = or disjoint i32 %_2.i.i.i168, %_0.i.i221.i.i
  %_68.i.i = add i32 %p.sroa.0.0468.i.i, 8
  %119 = zext i32 %_68.i.i to i64
  %_3.i7.i223.i.i = inttoptr i64 %119 to ptr
  %_0.i10.i224.i.i = load volatile i8, ptr %_3.i7.i223.i.i, align 1
  %_0.i9.i225.i.i = zext i8 %_0.i10.i224.i.i to i32
  %_4.i226.i.i = shl nuw i32 %_0.i9.i225.i.i, 24
  %_8.i227.i.i = add i32 %p.sroa.0.0468.i.i, 9
  %120 = zext i32 %_8.i227.i.i to i64
  %_3.i4.i228.i.i = inttoptr i64 %120 to ptr
  %_0.i11.i229.i.i = load volatile i8, ptr %_3.i4.i228.i.i, align 1
  %_0.i6.i230.i.i = zext i8 %_0.i11.i229.i.i to i32
  %_6.i231.i.i = shl nuw nsw i32 %_0.i6.i230.i.i, 16
  %_3.i232.i.i = or disjoint i32 %_6.i231.i.i, %_4.i226.i.i
  %_11.i233.i.i = add i32 %p.sroa.0.0468.i.i, 10
  %121 = zext i32 %_11.i233.i.i to i64
  %_3.i1.i234.i.i = inttoptr i64 %121 to ptr
  %_0.i12.i235.i.i = load volatile i8, ptr %_3.i1.i234.i.i, align 1
  %_0.i3.i236.i.i = zext i8 %_0.i12.i235.i.i to i32
  %_9.i237.i.i = shl nuw nsw i32 %_0.i3.i236.i.i, 8
  %_2.i238.i.i = or disjoint i32 %_3.i232.i.i, %_9.i237.i.i
  %_13.i239.i.i = add i32 %p.sroa.0.0468.i.i, 11
  %122 = zext i32 %_13.i239.i.i to i64
  %_3.i.i240.i.i = inttoptr i64 %122 to ptr
  %_0.i13.i241.i.i = load volatile i8, ptr %_3.i.i240.i.i, align 1
  %_0.i.i242.i.i = zext i8 %_0.i13.i241.i.i to i32
  %_0.i243.i.i = or disjoint i32 %_2.i238.i.i, %_0.i.i242.i.i
  %123 = add i32 %p.sroa.0.0468.i.i, 12
  %_72.i.i = sub i32 %limit.i.i, %123
  %_71.i.i = icmp ugt i32 %_0.i222.i.i, %_72.i.i
  %_74.i.i = icmp uge i32 %_0.i243.i.i, %_0.i142.i.i
  %or.cond9.i.i = or i1 %_71.i.i, %_74.i.i
  br i1 %or.cond9.i.i, label %bb2.i130, label %bb84.i.i

bb84.i.i:                                         ; preds = %bb78.i.i
  %field.i.i = add i32 %_0.i243.i.i, %_29.i.i
  %124 = icmp eq i32 %depth.sroa.0.0467.i.i, 1
  %125 = icmp eq i32 %_0.i222.i.i, 4
  %or.cond10.i.i = and i1 %124, %125
  br i1 %or.cond10.i.i, label %bb87.i.i, label %bb96.i.i

bb87.i.i:                                         ; preds = %bb84.i.i
  %_510.i244.i.i = icmp ult i32 %field.i.i, %string_end.i.i
  br i1 %_510.i244.i.i, label %bb2.preheader.i246.i.i, label %bb133.i.i

bb2.preheader.i246.i.i:                           ; preds = %bb87.i.i
  %126 = zext i32 %field.i.i to i64
  br label %bb2.i247.i.i

bb2.i247.i.i:                                     ; preds = %bb13.i256.i.i, %bb2.preheader.i246.i.i
  %indvars.iv.i248.i.i = phi i64 [ %126, %bb2.preheader.i246.i.i ], [ %indvars.iv.next.i257.i.i, %bb13.i256.i.i ]
  %name.sroa.0.011.i249.i.i = phi i32 [ 65856, %bb2.preheader.i246.i.i ], [ %130, %bb13.i256.i.i ]
  %_3.i5.i250.i.i = inttoptr i64 %indvars.iv.i248.i.i to ptr
  %_0.i8.i251.i.i = load volatile i8, ptr %_3.i5.i250.i.i, align 1
  %127 = zext i32 %name.sroa.0.011.i249.i.i to i64
  %_3.i.i252.i.i = inttoptr i64 %127 to ptr
  %_0.i9.i253.i.i = load volatile i8, ptr %_3.i.i252.i.i, align 1
  %128 = icmp eq i8 %_0.i9.i253.i.i, 0
  br i1 %128, label %bb5.i260.i.i, label %bb11.i254.i.i

bb5.i260.i.i:                                     ; preds = %bb2.i247.i.i
  %129 = icmp eq i8 %_0.i8.i251.i.i, 0
  br i1 %129, label %bb89.i.i, label %bb2.preheader.i265.i.i

bb11.i254.i.i:                                    ; preds = %bb2.i247.i.i
  %_11.not.i255.i.i = icmp eq i8 %_0.i8.i251.i.i, %_0.i9.i253.i.i
  br i1 %_11.not.i255.i.i, label %bb13.i256.i.i, label %bb2.preheader.i265.i.i

bb13.i256.i.i:                                    ; preds = %bb11.i254.i.i
  %130 = add i32 %name.sroa.0.011.i249.i.i, 1
  %indvars.iv.next.i257.i.i = add nuw nsw i64 %indvars.iv.i248.i.i, 1
  %lftr.wideiv.i258.i.i = trunc i64 %indvars.iv.next.i257.i.i to i32
  %exitcond.not.i259.i.i = icmp eq i32 %string_end.i.i, %lftr.wideiv.i258.i.i
  br i1 %exitcond.not.i259.i.i, label %bb2.preheader.i265.i.i, label %bb2.i247.i.i

bb96.i.i:                                         ; preds = %bb13.i275.i.i, %bb11.i273.i.i, %bb93.i.i, %bb5.i279.i.i, %bb84.i.i
  %size_cells.sroa.0.2.i.i = phi i32 [ %_0.i323.i.i, %bb93.i.i ], [ %size_cells.sroa.0.0463.i.i, %bb84.i.i ], [ %size_cells.sroa.0.0463.i.i, %bb5.i279.i.i ], [ %size_cells.sroa.0.0463.i.i, %bb11.i273.i.i ], [ %size_cells.sroa.0.0463.i.i, %bb13.i275.i.i ]
  %address_cells.sroa.0.2.i.i = phi i32 [ %address_cells.sroa.0.3.i.i, %bb93.i.i ], [ %address_cells.sroa.0.0464.i.i, %bb84.i.i ], [ %address_cells.sroa.0.3.i.i, %bb5.i279.i.i ], [ %address_cells.sroa.0.3.i.i, %bb11.i273.i.i ], [ %address_cells.sroa.0.3.i.i, %bb13.i275.i.i ]
  %131 = icmp eq i32 %depth.sroa.0.0467.i.i, 2
  %or.cond11.i.i = select i1 %131, i1 %memory.sroa.0.0.off0465.i.i, i1 false
  %_510.i324.i.i = icmp ult i32 %field.i.i, %string_end.i.i
  %or.cond438.i.i = select i1 %or.cond11.i.i, i1 %_510.i324.i.i, i1 false
  br i1 %or.cond438.i.i, label %bb2.preheader.i326.i.i, label %bb133.i.i

bb2.preheader.i265.i.i:                           ; preds = %bb13.i256.i.i, %bb11.i254.i.i, %bb89.i.i, %bb5.i260.i.i
  %address_cells.sroa.0.3.i.i = phi i32 [ %_0.i302.i.i, %bb89.i.i ], [ %address_cells.sroa.0.0464.i.i, %bb5.i260.i.i ], [ %address_cells.sroa.0.0464.i.i, %bb11.i254.i.i ], [ %address_cells.sroa.0.0464.i.i, %bb13.i256.i.i ]
  br label %bb2.i266.i.i

bb2.i266.i.i:                                     ; preds = %bb13.i275.i.i, %bb2.preheader.i265.i.i
  %indvars.iv.i267.i.i = phi i64 [ %126, %bb2.preheader.i265.i.i ], [ %indvars.iv.next.i276.i.i, %bb13.i275.i.i ]
  %name.sroa.0.011.i268.i.i = phi i32 [ 65871, %bb2.preheader.i265.i.i ], [ %135, %bb13.i275.i.i ]
  %_3.i5.i269.i.i = inttoptr i64 %indvars.iv.i267.i.i to ptr
  %_0.i8.i270.i.i = load volatile i8, ptr %_3.i5.i269.i.i, align 1
  %132 = zext i32 %name.sroa.0.011.i268.i.i to i64
  %_3.i.i271.i.i = inttoptr i64 %132 to ptr
  %_0.i9.i272.i.i = load volatile i8, ptr %_3.i.i271.i.i, align 1
  %133 = icmp eq i8 %_0.i9.i272.i.i, 0
  br i1 %133, label %bb5.i279.i.i, label %bb11.i273.i.i

bb5.i279.i.i:                                     ; preds = %bb2.i266.i.i
  %134 = icmp eq i8 %_0.i8.i270.i.i, 0
  br i1 %134, label %bb93.i.i, label %bb96.i.i

bb11.i273.i.i:                                    ; preds = %bb2.i266.i.i
  %_11.not.i274.i.i = icmp eq i8 %_0.i8.i270.i.i, %_0.i9.i272.i.i
  br i1 %_11.not.i274.i.i, label %bb13.i275.i.i, label %bb96.i.i

bb13.i275.i.i:                                    ; preds = %bb11.i273.i.i
  %135 = add i32 %name.sroa.0.011.i268.i.i, 1
  %indvars.iv.next.i276.i.i = add nuw nsw i64 %indvars.iv.i267.i.i, 1
  %lftr.wideiv.i277.i.i = trunc i64 %indvars.iv.next.i276.i.i to i32
  %exitcond.not.i278.i.i = icmp eq i32 %string_end.i.i, %lftr.wideiv.i277.i.i
  br i1 %exitcond.not.i278.i.i, label %bb96.i.i, label %bb2.i266.i.i

bb89.i.i:                                         ; preds = %bb5.i260.i.i
  %136 = zext i32 %123 to i64
  %_3.i7.i282.i.i = inttoptr i64 %136 to ptr
  %_0.i10.i283.i.i = load volatile i8, ptr %_3.i7.i282.i.i, align 1
  %_0.i9.i284.i.i = zext i8 %_0.i10.i283.i.i to i32
  %_4.i285.i.i = shl nuw i32 %_0.i9.i284.i.i, 24
  %_8.i286.i.i = add i32 %p.sroa.0.0468.i.i, 13
  %137 = zext i32 %_8.i286.i.i to i64
  %_3.i4.i287.i.i = inttoptr i64 %137 to ptr
  %_0.i11.i288.i.i = load volatile i8, ptr %_3.i4.i287.i.i, align 1
  %_0.i6.i289.i.i = zext i8 %_0.i11.i288.i.i to i32
  %_6.i290.i.i = shl nuw nsw i32 %_0.i6.i289.i.i, 16
  %_3.i291.i.i = or disjoint i32 %_6.i290.i.i, %_4.i285.i.i
  %_11.i292.i.i = add i32 %p.sroa.0.0468.i.i, 14
  %138 = zext i32 %_11.i292.i.i to i64
  %_3.i1.i293.i.i = inttoptr i64 %138 to ptr
  %_0.i12.i294.i.i = load volatile i8, ptr %_3.i1.i293.i.i, align 1
  %_0.i3.i295.i.i = zext i8 %_0.i12.i294.i.i to i32
  %_9.i296.i.i = shl nuw nsw i32 %_0.i3.i295.i.i, 8
  %_2.i297.i.i = or disjoint i32 %_3.i291.i.i, %_9.i296.i.i
  %_13.i298.i.i = add i32 %p.sroa.0.0468.i.i, 15
  %139 = zext i32 %_13.i298.i.i to i64
  %_3.i.i299.i.i = inttoptr i64 %139 to ptr
  %_0.i13.i300.i.i = load volatile i8, ptr %_3.i.i299.i.i, align 1
  %_0.i.i301.i.i = zext i8 %_0.i13.i300.i.i to i32
  %_0.i302.i.i = or disjoint i32 %_2.i297.i.i, %_0.i.i301.i.i
  br label %bb2.preheader.i265.i.i

bb93.i.i:                                         ; preds = %bb5.i279.i.i
  %140 = zext i32 %123 to i64
  %_3.i7.i303.i.i = inttoptr i64 %140 to ptr
  %_0.i10.i304.i.i = load volatile i8, ptr %_3.i7.i303.i.i, align 1
  %_0.i9.i305.i.i = zext i8 %_0.i10.i304.i.i to i32
  %_4.i306.i.i = shl nuw i32 %_0.i9.i305.i.i, 24
  %_8.i307.i.i = add i32 %p.sroa.0.0468.i.i, 13
  %141 = zext i32 %_8.i307.i.i to i64
  %_3.i4.i308.i.i = inttoptr i64 %141 to ptr
  %_0.i11.i309.i.i = load volatile i8, ptr %_3.i4.i308.i.i, align 1
  %_0.i6.i310.i.i = zext i8 %_0.i11.i309.i.i to i32
  %_6.i311.i.i = shl nuw nsw i32 %_0.i6.i310.i.i, 16
  %_3.i312.i.i = or disjoint i32 %_6.i311.i.i, %_4.i306.i.i
  %_11.i313.i.i = add i32 %p.sroa.0.0468.i.i, 14
  %142 = zext i32 %_11.i313.i.i to i64
  %_3.i1.i314.i.i = inttoptr i64 %142 to ptr
  %_0.i12.i315.i.i = load volatile i8, ptr %_3.i1.i314.i.i, align 1
  %_0.i3.i316.i.i = zext i8 %_0.i12.i315.i.i to i32
  %_9.i317.i.i = shl nuw nsw i32 %_0.i3.i316.i.i, 8
  %_2.i318.i.i = or disjoint i32 %_3.i312.i.i, %_9.i317.i.i
  %_13.i319.i.i = add i32 %p.sroa.0.0468.i.i, 15
  %143 = zext i32 %_13.i319.i.i to i64
  %_3.i.i320.i.i = inttoptr i64 %143 to ptr
  %_0.i13.i321.i.i = load volatile i8, ptr %_3.i.i320.i.i, align 1
  %_0.i.i322.i.i = zext i8 %_0.i13.i321.i.i to i32
  %_0.i323.i.i = or disjoint i32 %_2.i318.i.i, %_0.i.i322.i.i
  br label %bb96.i.i

bb133.i.i:                                        ; preds = %bb13.i336.i.i, %bb11.i334.i.i, %bb130.i.i, %bb109.i.i, %bb5.i340.i.i, %bb96.i.i, %bb87.i.i
  %address_cells.sroa.0.2436.i.i = phi i32 [ %address_cells.sroa.0.2.i.i, %bb96.i.i ], [ %address_cells.sroa.0.2.i.i, %bb5.i340.i.i ], [ %address_cells.sroa.0.0464.i.i, %bb87.i.i ], [ %address_cells.sroa.0.2.i.i, %bb109.i.i ], [ %address_cells.sroa.0.2.i.i, %bb130.i.i ], [ %address_cells.sroa.0.2.i.i, %bb11.i334.i.i ], [ %address_cells.sroa.0.2.i.i, %bb13.i336.i.i ]
  %size_cells.sroa.0.2435.i.i = phi i32 [ %size_cells.sroa.0.2.i.i, %bb96.i.i ], [ %size_cells.sroa.0.2.i.i, %bb5.i340.i.i ], [ %size_cells.sroa.0.0463.i.i, %bb87.i.i ], [ %size_cells.sroa.0.2.i.i, %bb109.i.i ], [ %size_cells.sroa.0.2.i.i, %bb130.i.i ], [ %size_cells.sroa.0.2.i.i, %bb11.i334.i.i ], [ %size_cells.sroa.0.2.i.i, %bb13.i336.i.i ]
  %result.sroa.0.2.i.i = phi i32 [ %result.sroa.0.0469.i.i, %bb96.i.i ], [ %result.sroa.0.0469.i.i, %bb5.i340.i.i ], [ %result.sroa.0.0469.i.i, %bb87.i.i ], [ %result.sroa.0.0469.i.i, %bb109.i.i ], [ %result.sroa.0.4.i.i, %bb130.i.i ], [ %result.sroa.0.0469.i.i, %bb11.i334.i.i ], [ %result.sroa.0.0469.i.i, %bb13.i336.i.i ]
  %_123.i.i = add i32 %_0.i222.i.i, %123
  %_122.i.i = add i32 %_123.i.i, 3
  %144 = and i32 %_122.i.i, -4
  br label %bb145.i.i

bb2.preheader.i326.i.i:                           ; preds = %bb96.i.i
  %145 = zext i32 %field.i.i to i64
  br label %bb2.i327.i.i

bb2.i327.i.i:                                     ; preds = %bb13.i336.i.i, %bb2.preheader.i326.i.i
  %indvars.iv.i328.i.i = phi i64 [ %145, %bb2.preheader.i326.i.i ], [ %indvars.iv.next.i337.i.i, %bb13.i336.i.i ]
  %name.sroa.0.011.i329.i.i = phi i32 [ 65883, %bb2.preheader.i326.i.i ], [ %149, %bb13.i336.i.i ]
  %_3.i5.i330.i.i = inttoptr i64 %indvars.iv.i328.i.i to ptr
  %_0.i8.i331.i.i = load volatile i8, ptr %_3.i5.i330.i.i, align 1
  %146 = zext i32 %name.sroa.0.011.i329.i.i to i64
  %_3.i.i332.i.i = inttoptr i64 %146 to ptr
  %_0.i9.i333.i.i = load volatile i8, ptr %_3.i.i332.i.i, align 1
  %147 = icmp eq i8 %_0.i9.i333.i.i, 0
  br i1 %147, label %bb5.i340.i.i, label %bb11.i334.i.i

bb5.i340.i.i:                                     ; preds = %bb2.i327.i.i
  %148 = icmp eq i8 %_0.i8.i331.i.i, 0
  br i1 %148, label %bb100.i.i, label %bb133.i.i

bb11.i334.i.i:                                    ; preds = %bb2.i327.i.i
  %_11.not.i335.i.i = icmp eq i8 %_0.i8.i331.i.i, %_0.i9.i333.i.i
  br i1 %_11.not.i335.i.i, label %bb13.i336.i.i, label %bb133.i.i

bb13.i336.i.i:                                    ; preds = %bb11.i334.i.i
  %149 = add i32 %name.sroa.0.011.i329.i.i, 1
  %indvars.iv.next.i337.i.i = add nuw nsw i64 %indvars.iv.i328.i.i, 1
  %lftr.wideiv.i338.i.i = trunc i64 %indvars.iv.next.i337.i.i to i32
  %exitcond.not.i339.i.i = icmp eq i32 %string_end.i.i, %lftr.wideiv.i338.i.i
  br i1 %exitcond.not.i339.i.i, label %bb133.i.i, label %bb2.i327.i.i

bb100.i.i:                                        ; preds = %bb5.i340.i.i
  %150 = add i32 %address_cells.sroa.0.2.i.i, -3
  %or.cond12.i.i = icmp ult i32 %150, -2
  %151 = add i32 %size_cells.sroa.0.2.i.i, -3
  %152 = icmp ult i32 %151, -2
  %or.cond14.i.i = select i1 %or.cond12.i.i, i1 true, i1 %152
  br i1 %or.cond14.i.i, label %bb2.i130, label %bb109.i.i

bb109.i.i:                                        ; preds = %bb100.i.i
  %_95.i.i = add nuw nsw i32 %address_cells.sroa.0.2.i.i, %size_cells.sroa.0.2.i.i
  %stride.i.i = shl nuw nsw i32 %_95.i.i, 2
  %prop_end.i.i = add i32 %_0.i222.i.i, %123
  %_101452.i.i = icmp ult i32 %123, %prop_end.i.i
  br i1 %_101452.i.i, label %bb111.lr.ph.i.i, label %bb133.i.i

bb111.lr.ph.i.i:                                  ; preds = %bb109.i.i
  %_109.i.i = shl nuw nsw i32 %address_cells.sroa.0.2.i.i, 2
  %_108.i.i = add nsw i32 %_109.i.i, -4
  %_112.i.i = shl nuw nsw i32 %size_cells.sroa.0.2.i.i, 2
  %153 = icmp eq i32 %address_cells.sroa.0.2.i.i, 1
  %154 = icmp eq i32 %size_cells.sroa.0.2.i.i, 1
  br label %bb111.i.i

bb111.i.i:                                        ; preds = %bb130.i.i, %bb111.lr.ph.i.i
  %result.sroa.0.3455.i.i = phi i32 [ %result.sroa.0.0469.i.i, %bb111.lr.ph.i.i ], [ %result.sroa.0.4.i.i, %bb130.i.i ]
  %pos.sroa.0.0453.i.i = phi i32 [ %123, %bb111.lr.ph.i.i ], [ %180, %bb130.i.i ]
  %_104.i.i = sub nuw i32 %prop_end.i.i, %pos.sroa.0.0453.i.i
  %_103.i.i = icmp ult i32 %_104.i.i, %stride.i.i
  br i1 %_103.i.i, label %bb2.i130, label %bb113.i.i

bb113.i.i:                                        ; preds = %bb111.i.i
  %addr_pos.i.i = add i32 %_108.i.i, %pos.sroa.0.0453.i.i
  %size_pos.i.i = add i32 %addr_pos.i.i, %_112.i.i
  br i1 %153, label %bb118.i.i, label %bb115.i.i

bb115.i.i:                                        ; preds = %bb113.i.i
  %155 = zext i32 %pos.sroa.0.0453.i.i to i64
  %_3.i7.i343.i.i = inttoptr i64 %155 to ptr
  %_0.i10.i344.i.i = load volatile i8, ptr %_3.i7.i343.i.i, align 1
  %_8.i347.i.i = add nuw i32 %pos.sroa.0.0453.i.i, 1
  %156 = zext i32 %_8.i347.i.i to i64
  %_3.i4.i348.i.i = inttoptr i64 %156 to ptr
  %_0.i11.i349.i.i = load volatile i8, ptr %_3.i4.i348.i.i, align 1
  %_11.i353.i.i = add i32 %pos.sroa.0.0453.i.i, 2
  %157 = zext i32 %_11.i353.i.i to i64
  %_3.i1.i354.i.i = inttoptr i64 %157 to ptr
  %_0.i12.i355.i.i = load volatile i8, ptr %_3.i1.i354.i.i, align 1
  %_13.i359.i.i = add i32 %pos.sroa.0.0453.i.i, 3
  %158 = zext i32 %_13.i359.i.i to i64
  %_3.i.i360.i.i = inttoptr i64 %158 to ptr
  %_0.i13.i361.i.i = load volatile i8, ptr %_3.i.i360.i.i, align 1
  %159 = or i8 %_0.i11.i349.i.i, %_0.i10.i344.i.i
  %160 = or i8 %159, %_0.i12.i355.i.i
  %161 = or i8 %160, %_0.i13.i361.i.i
  %162 = icmp eq i8 %161, 0
  br i1 %162, label %bb118.i.i, label %bb130.i.i

bb118.i.i:                                        ; preds = %bb115.i.i, %bb113.i.i
  %163 = zext i32 %addr_pos.i.i to i64
  %_3.i7.i364.i.i = inttoptr i64 %163 to ptr
  %_0.i10.i365.i.i = load volatile i8, ptr %_3.i7.i364.i.i, align 1
  %_0.i9.i366.i.i = zext i8 %_0.i10.i365.i.i to i32
  %_4.i367.i.i = shl nuw i32 %_0.i9.i366.i.i, 24
  %_8.i368.i.i = add i32 %addr_pos.i.i, 1
  %164 = zext i32 %_8.i368.i.i to i64
  %_3.i4.i369.i.i = inttoptr i64 %164 to ptr
  %_0.i11.i370.i.i = load volatile i8, ptr %_3.i4.i369.i.i, align 1
  %_0.i6.i371.i.i = zext i8 %_0.i11.i370.i.i to i32
  %_6.i372.i.i = shl nuw nsw i32 %_0.i6.i371.i.i, 16
  %_3.i373.i.i = or disjoint i32 %_6.i372.i.i, %_4.i367.i.i
  %_11.i374.i.i = add i32 %addr_pos.i.i, 2
  %165 = zext i32 %_11.i374.i.i to i64
  %_3.i1.i375.i.i = inttoptr i64 %165 to ptr
  %_0.i12.i376.i.i = load volatile i8, ptr %_3.i1.i375.i.i, align 1
  %_0.i3.i377.i.i = zext i8 %_0.i12.i376.i.i to i32
  %_9.i378.i.i = shl nuw nsw i32 %_0.i3.i377.i.i, 8
  %_2.i379.i.i = or disjoint i32 %_3.i373.i.i, %_9.i378.i.i
  %_13.i380.i.i = add i32 %addr_pos.i.i, 3
  %166 = zext i32 %_13.i380.i.i to i64
  %_3.i.i381.i.i = inttoptr i64 %166 to ptr
  %_0.i13.i382.i.i = load volatile i8, ptr %_3.i.i381.i.i, align 1
  %_0.i.i383.i.i = zext i8 %_0.i13.i382.i.i to i32
  %_0.i384.i.i = or disjoint i32 %_2.i379.i.i, %_0.i.i383.i.i
  %167 = icmp eq i32 %_0.i384.i.i, 1073741824
  br i1 %167, label %bb120.i.i, label %bb130.i.i

bb120.i.i:                                        ; preds = %bb118.i.i
  br i1 %154, label %bb125.i.i, label %bb122.i.i

bb122.i.i:                                        ; preds = %bb120.i.i
  %_120.i.i = add i32 %pos.sroa.0.0453.i.i, %_109.i.i
  %168 = zext i32 %_120.i.i to i64
  %_3.i7.i385.i.i = inttoptr i64 %168 to ptr
  %_0.i10.i386.i.i = load volatile i8, ptr %_3.i7.i385.i.i, align 1
  %_8.i389.i.i = add i32 %_120.i.i, 1
  %169 = zext i32 %_8.i389.i.i to i64
  %_3.i4.i390.i.i = inttoptr i64 %169 to ptr
  %_0.i11.i391.i.i = load volatile i8, ptr %_3.i4.i390.i.i, align 1
  %_11.i395.i.i = add i32 %_120.i.i, 2
  %170 = zext i32 %_11.i395.i.i to i64
  %_3.i1.i396.i.i = inttoptr i64 %170 to ptr
  %_0.i12.i397.i.i = load volatile i8, ptr %_3.i1.i396.i.i, align 1
  %_13.i401.i.i = add i32 %_120.i.i, 3
  %171 = zext i32 %_13.i401.i.i to i64
  %_3.i.i402.i.i = inttoptr i64 %171 to ptr
  %_0.i13.i403.i.i = load volatile i8, ptr %_3.i.i402.i.i, align 1
  %172 = or i8 %_0.i11.i391.i.i, %_0.i10.i386.i.i
  %173 = or i8 %172, %_0.i12.i397.i.i
  %174 = or i8 %173, %_0.i13.i403.i.i
  %175 = icmp eq i8 %174, 0
  br i1 %175, label %bb125.i.i, label %bb130.i.i

bb125.i.i:                                        ; preds = %bb122.i.i, %bb120.i.i
  %176 = zext i32 %size_pos.i.i to i64
  %_3.i7.i406.i.i = inttoptr i64 %176 to ptr
  %_0.i10.i407.i.i = load volatile i8, ptr %_3.i7.i406.i.i, align 1
  %_0.i9.i408.i.i = zext i8 %_0.i10.i407.i.i to i32
  %_4.i409.i.i = shl nuw i32 %_0.i9.i408.i.i, 24
  %_8.i410.i.i = add i32 %size_pos.i.i, 1
  %177 = zext i32 %_8.i410.i.i to i64
  %_3.i4.i411.i.i = inttoptr i64 %177 to ptr
  %_0.i11.i412.i.i = load volatile i8, ptr %_3.i4.i411.i.i, align 1
  %_0.i6.i413.i.i = zext i8 %_0.i11.i412.i.i to i32
  %_6.i414.i.i = shl nuw nsw i32 %_0.i6.i413.i.i, 16
  %_3.i415.i.i = or disjoint i32 %_6.i414.i.i, %_4.i409.i.i
  %_11.i416.i.i = add i32 %size_pos.i.i, 2
  %178 = zext i32 %_11.i416.i.i to i64
  %_3.i1.i417.i.i = inttoptr i64 %178 to ptr
  %_0.i12.i418.i.i = load volatile i8, ptr %_3.i1.i417.i.i, align 1
  %_0.i3.i419.i.i = zext i8 %_0.i12.i418.i.i to i32
  %_9.i420.i.i = shl nuw nsw i32 %_0.i3.i419.i.i, 8
  %_2.i421.i.i = or disjoint i32 %_3.i415.i.i, %_9.i420.i.i
  %_13.i422.i.i = add i32 %size_pos.i.i, 3
  %179 = zext i32 %_13.i422.i.i to i64
  %_3.i.i423.i.i = inttoptr i64 %179 to ptr
  %_0.i13.i424.i.i = load volatile i8, ptr %_3.i.i423.i.i, align 1
  %_0.i.i425.i.i = zext i8 %_0.i13.i424.i.i to i32
  %_0.i426.i.i = or disjoint i32 %_2.i421.i.i, %_0.i.i425.i.i
  br label %bb130.i.i

bb130.i.i:                                        ; preds = %bb125.i.i, %bb122.i.i, %bb118.i.i, %bb115.i.i
  %result.sroa.0.4.i.i = phi i32 [ %_0.i426.i.i, %bb125.i.i ], [ %result.sroa.0.3455.i.i, %bb122.i.i ], [ %result.sroa.0.3455.i.i, %bb118.i.i ], [ %result.sroa.0.3455.i.i, %bb115.i.i ]
  %180 = add i32 %pos.sroa.0.0453.i.i, %stride.i.i
  %_101.i.i = icmp ult i32 %180, %prop_end.i.i
  br i1 %_101.i.i, label %bb111.i.i, label %bb133.i.i

bb135.i.i:                                        ; preds = %bb36.i.i156
  %181 = icmp eq i32 %depth.sroa.0.0467.i.i, 0
  %or.cond16.i.i = select i1 %181, i1 %root_seen.sroa.0.0.off0466.i.i, i1 false
  %182 = icmp ne i32 %result.sroa.0.0469.i.i, 0
  %or.cond.not.i = select i1 %or.cond16.i.i, i1 %182, i1 false
  br i1 %or.cond.not.i, label %bb3.i163, label %bb2.i130

bb2.i130:                                         ; preds = %bb100.i.i, %bb78.i.i, %bb73.i.i166, %bb66.i.i169, %bb145.i.i, %bb59.i.i, %bb42.i.i, %bb39.i.i, %bb36.i.i156, %bb111.i.i, %bb135.i.i, %bb33.i.i155, %bb27.i.i152, %bb23.i.i, %bb17.i.i145, %bb13.i.i143, %bb10.i.i142, %bb3.i.i, %bb27.i
  %_0.i24.i.i131 = load volatile i8, ptr inttoptr (i64 65910 to ptr), align 2
  %183 = icmp eq i8 %_0.i24.i.i131, 0
  br i1 %183, label %bb17, label %bb1.i.preheader.i.i132

bb1.i.preheader.i.i132:                           ; preds = %bb2.i130, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i.i137
  %_0.i7.in.i.i133 = phi i8 [ %_0.i2.i.i139, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i.i137 ], [ %_0.i24.i.i131, %bb2.i130 ]
  %address.sroa.0.06.i.i134 = phi i32 [ %185, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i.i137 ], [ 65910, %bb2.i130 ]
  br label %bb1.i.i.i135

bb1.i.i.i135:                                     ; preds = %bb1.i.i.i135, %bb1.i.preheader.i.i132
  %_0.i1.i.i.i136 = load volatile i32, ptr inttoptr (i64 150994968 to ptr), align 8
  %_2.i.i1.i = and i32 %_0.i1.i.i.i136, 32
  %184 = icmp eq i32 %_2.i.i1.i, 0
  br i1 %184, label %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i.i137, label %bb1.i.i.i135

_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i.i137:   ; preds = %bb1.i.i.i135
  %_0.i7.i.i138 = zext i8 %_0.i7.in.i.i133 to i32
  store volatile i32 %_0.i7.i.i138, ptr inttoptr (i64 150994944 to ptr), align 16777216
  %185 = add i32 %address.sroa.0.06.i.i134, 1
  %186 = zext i32 %185 to i64
  %_3.i.i2.i = inttoptr i64 %186 to ptr
  %_0.i2.i.i139 = load volatile i8, ptr %_3.i.i2.i, align 1
  %187 = icmp eq i8 %_0.i2.i.i139, 0
  br i1 %187, label %bb17, label %bb1.i.preheader.i.i132

bb3.i163:                                         ; preds = %bb135.i.i
  %_0.i24.i4.i = load volatile i8, ptr inttoptr (i64 65887 to ptr), align 1
  %188 = icmp eq i8 %_0.i24.i4.i, 0
  br i1 %188, label %_RNvCs76KHTDODLsn_6kernel3say.exit16.i, label %bb1.i.preheader.i5.i

bb1.i.preheader.i5.i:                             ; preds = %bb3.i163, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i11.i
  %_0.i7.in.i6.i = phi i8 [ %_0.i2.i14.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i11.i ], [ %_0.i24.i4.i, %bb3.i163 ]
  %address.sroa.0.06.i7.i = phi i32 [ %190, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i11.i ], [ 65887, %bb3.i163 ]
  br label %bb1.i.i8.i

bb1.i.i8.i:                                       ; preds = %bb1.i.i8.i, %bb1.i.preheader.i5.i
  %_0.i1.i.i9.i = load volatile i32, ptr inttoptr (i64 150994968 to ptr), align 8
  %_2.i.i10.i = and i32 %_0.i1.i.i9.i, 32
  %189 = icmp eq i32 %_2.i.i10.i, 0
  br i1 %189, label %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i11.i, label %bb1.i.i8.i

_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i11.i:    ; preds = %bb1.i.i8.i
  %_0.i7.i12.i = zext i8 %_0.i7.in.i6.i to i32
  store volatile i32 %_0.i7.i12.i, ptr inttoptr (i64 150994944 to ptr), align 16777216
  %190 = add i32 %address.sroa.0.06.i7.i, 1
  %191 = zext i32 %190 to i64
  %_3.i.i13.i = inttoptr i64 %191 to ptr
  %_0.i2.i14.i = load volatile i8, ptr %_3.i.i13.i, align 1
  %192 = icmp eq i8 %_0.i2.i14.i, 0
  br i1 %192, label %_RNvCs76KHTDODLsn_6kernel3say.exit16.i, label %bb1.i.preheader.i5.i

_RNvCs76KHTDODLsn_6kernel3say.exit16.i:           ; preds = %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i11.i, %bb3.i163
  %_5.i164 = lshr i32 %result.sroa.0.0469.i.i, 20
; call kernel::decimal
  tail call fastcc void @_RNvCs76KHTDODLsn_6kernel7decimal(i32 noundef %_5.i164) #6
  %_0.i24.i17.i = load volatile i8, ptr inttoptr (i64 65903 to ptr), align 1
  %193 = icmp eq i8 %_0.i24.i17.i, 0
  br i1 %193, label %bb17, label %bb1.i.preheader.i18.i

bb1.i.preheader.i18.i:                            ; preds = %_RNvCs76KHTDODLsn_6kernel3say.exit16.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i24.i
  %_0.i7.in.i19.i = phi i8 [ %_0.i2.i27.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i24.i ], [ %_0.i24.i17.i, %_RNvCs76KHTDODLsn_6kernel3say.exit16.i ]
  %address.sroa.0.06.i20.i = phi i32 [ %195, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i24.i ], [ 65903, %_RNvCs76KHTDODLsn_6kernel3say.exit16.i ]
  br label %bb1.i.i21.i

bb1.i.i21.i:                                      ; preds = %bb1.i.i21.i, %bb1.i.preheader.i18.i
  %_0.i1.i.i22.i = load volatile i32, ptr inttoptr (i64 150994968 to ptr), align 8
  %_2.i.i23.i = and i32 %_0.i1.i.i22.i, 32
  %194 = icmp eq i32 %_2.i.i23.i, 0
  br i1 %194, label %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i24.i, label %bb1.i.i21.i

_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i24.i:    ; preds = %bb1.i.i21.i
  %_0.i7.i25.i = zext i8 %_0.i7.in.i19.i to i32
  store volatile i32 %_0.i7.i25.i, ptr inttoptr (i64 150994944 to ptr), align 16777216
  %195 = add i32 %address.sroa.0.06.i20.i, 1
  %196 = zext i32 %195 to i64
  %_3.i.i26.i165 = inttoptr i64 %196 to ptr
  %_0.i2.i27.i = load volatile i8, ptr %_3.i.i26.i165, align 1
  %197 = icmp eq i8 %_0.i2.i27.i, 0
  br i1 %197, label %bb17, label %bb1.i.preheader.i18.i

bb34.i:                                           ; preds = %bb4.i69.i, %bb2.i64.i, %_RNvCs76KHTDODLsn_6kernel9same_word.exit82.i
  br i1 %.not, label %bb46.i, label %bb2.i86.i

bb32.i:                                           ; preds = %_RNvCs76KHTDODLsn_6kernel9same_word.exit82.i
  %_32.i = add i32 %spec.select294.i, 1077940224
  %_34.i = sub i32 %len.sroa.0.0.ph, %spec.select294.i
; call kernel::print_bytes
  tail call fastcc void @_RNvCs76KHTDODLsn_6kernel11print_bytes(i32 noundef %_32.i, i32 noundef %_34.i) #6
  br label %bb17

bb1.i97.i:                                        ; preds = %bb4.i91.i
  %indvars.iv.next.i98.i = add nuw nsw i64 %indvars.iv.i87.i, 1
  %exitcond.not.i99.i = icmp eq i64 %indvars.iv.next.i98.i, %wide.trip.count.i
  br i1 %exitcond.not.i99.i, label %_RNvCs76KHTDODLsn_6kernel9same_word.exit104.i, label %bb2.i86.i

bb2.i86.i:                                        ; preds = %bb34.i, %bb1.i97.i
  %indvars.iv.i87.i = phi i64 [ %indvars.iv.next.i98.i, %bb1.i97.i ], [ 0, %bb34.i ]
  %_7.i88.i = add nuw i64 %indvars.iv.i87.i, 65830
  %198 = and i64 %_7.i88.i, 4294967295
  %_3.i4.i89.i = inttoptr i64 %198 to ptr
  %_0.i11.i90.i = load volatile i8, ptr %_3.i4.i89.i, align 1
  %199 = icmp eq i8 %_0.i11.i90.i, 0
  br i1 %199, label %bb46.i, label %bb4.i91.i

bb4.i91.i:                                        ; preds = %bb2.i86.i
  %_11.i92.i = add nuw i64 %indvars.iv.i87.i, 1077940224
  %200 = and i64 %_11.i92.i, 4294967295
  %_3.i.i93.i = inttoptr i64 %200 to ptr
  %_0.i12.i94.i = load volatile i8, ptr %_3.i.i93.i, align 1
  %_9.not.i95.i = icmp eq i8 %_0.i11.i90.i, %_0.i12.i94.i
  br i1 %_9.not.i95.i, label %bb1.i97.i, label %bb46.i

_RNvCs76KHTDODLsn_6kernel9same_word.exit104.i:    ; preds = %bb1.i97.i
  %_15.i101.i = add i32 %len.sroa.0.0.ph, 65830
  %201 = zext i32 %_15.i101.i to i64
  %_3.i7.i102.i = inttoptr i64 %201 to ptr
  %_0.i10.i103.i = load volatile i8, ptr %_3.i7.i102.i, align 1
  %202 = icmp eq i8 %_0.i10.i103.i, 0
  br i1 %202, label %bb37.i, label %bb46.i

bb46.i:                                           ; preds = %bb4.i91.i, %bb2.i86.i, %_RNvCs76KHTDODLsn_6kernel9same_word.exit104.i, %bb34.i
  br i1 %_413.not.i61.i, label %_RNvCs76KHTDODLsn_6kernel9same_word.exit126.i, label %bb2.preheader.i106.i

bb2.preheader.i106.i:                             ; preds = %bb46.i
  %wide.trip.count.i107.i = zext i32 %word.sroa.0.0.lcssa290.i to i64
  br label %bb2.i108.i

bb1.i119.i:                                       ; preds = %bb4.i113.i
  %indvars.iv.next.i120.i = add nuw nsw i64 %indvars.iv.i109.i, 1
  %exitcond.not.i121.i = icmp eq i64 %indvars.iv.next.i120.i, %wide.trip.count.i107.i
  br i1 %exitcond.not.i121.i, label %_RNvCs76KHTDODLsn_6kernel9same_word.exit126.i, label %bb2.i108.i

bb2.i108.i:                                       ; preds = %bb1.i119.i, %bb2.preheader.i106.i
  %indvars.iv.i109.i = phi i64 [ 0, %bb2.preheader.i106.i ], [ %indvars.iv.next.i120.i, %bb1.i119.i ]
  %_7.i110.i = add nuw nsw i64 %indvars.iv.i109.i, 65835
  %203 = and i64 %_7.i110.i, 4294967295
  %_3.i4.i111.i = inttoptr i64 %203 to ptr
  %_0.i11.i112.i = load volatile i8, ptr %_3.i4.i111.i, align 1
  %204 = icmp eq i8 %_0.i11.i112.i, 0
  br i1 %204, label %bb53.i, label %bb4.i113.i

bb4.i113.i:                                       ; preds = %bb2.i108.i
  %_11.i114.i = add nuw nsw i64 %indvars.iv.i109.i, 1077940224
  %205 = and i64 %_11.i114.i, 4294967295
  %_3.i.i115.i = inttoptr i64 %205 to ptr
  %_0.i12.i116.i = load volatile i8, ptr %_3.i.i115.i, align 1
  %_9.not.i117.i = icmp eq i8 %_0.i11.i112.i, %_0.i12.i116.i
  br i1 %_9.not.i117.i, label %bb1.i119.i, label %bb53.i

_RNvCs76KHTDODLsn_6kernel9same_word.exit126.i:    ; preds = %bb1.i119.i, %bb46.i
  %_15.i123.i = add i32 %word.sroa.0.0.lcssa290.i, 65835
  %206 = zext i32 %_15.i123.i to i64
  %_3.i7.i124.i = inttoptr i64 %206 to ptr
  %_0.i10.i125.i = load volatile i8, ptr %_3.i7.i124.i, align 1
  %207 = icmp eq i8 %_0.i10.i125.i, 0
  br i1 %207, label %bb48.i, label %bb53.i

bb37.i:                                           ; preds = %_RNvCs76KHTDODLsn_6kernel9same_word.exit104.i
  br i1 %48, label %bb41.i, label %bb38.i

bb53.i:                                           ; preds = %bb4.i113.i, %bb2.i108.i, %_RNvCs76KHTDODLsn_6kernel9same_word.exit126.i
  br i1 %.not, label %bb7.i156.i, label %bb2.i137.i

bb48.i:                                           ; preds = %_RNvCs76KHTDODLsn_6kernel9same_word.exit126.i
  %_46.i = add i32 %spec.select294.i, 1077940224
  %_48.i = sub i32 %len.sroa.0.0.ph, %spec.select294.i
; call kernel::newest
  %previous.i.i = tail call fastcc noundef i32 @_RNvCs76KHTDODLsn_6kernel6newest(i32 noundef range(i32 0, 167788544) %_0.sroa.0.0.i) #6
  %208 = icmp eq i32 %previous.i.i, 3
  %_5.i.i = icmp ugt i32 %_48.i, 120
  %or.cond.i.i58 = or i1 %_5.i.i, %208
  br i1 %or.cond.i.i58, label %bb51.i, label %bb4.i127.i

bb4.i127.i:                                       ; preds = %bb48.i
  %209 = icmp eq i32 %previous.i.i, 0
  br i1 %209, label %bb13.i.i, label %bb5.i.i

bb13.i.i:                                         ; preds = %bb10.i.i, %bb4.i127.i
  %sequence.sroa.0.0.i.i = phi i32 [ 1, %bb4.i127.i ], [ %_0.i.i.i, %bb10.i.i ]
  %target.sroa.0.0.i.i = phi i32 [ 1, %bb4.i127.i ], [ %212, %bb10.i.i ]
  br label %bb15.i.i

bb5.i.i:                                          ; preds = %bb4.i127.i
; call kernel::transfer
  %_7.i128.i = tail call fastcc noundef zeroext i1 @_RNvCs76KHTDODLsn_6kernel8transfer(i32 noundef range(i32 0, 167788544) %_0.sroa.0.0.i, i32 noundef 0, i32 noundef %previous.i.i) #6
  br i1 %_7.i128.i, label %bb7.i.i59, label %bb51.i

bb7.i.i59:                                        ; preds = %bb5.i.i
  %_0.i3.i.i.i = load volatile i32, ptr inttoptr (i64 1078018056 to ptr), align 8
  %_0.i4.i.i.i = load volatile i32, ptr inttoptr (i64 1078018048 to ptr), align 16384
  %210 = icmp eq i32 %_0.i4.i.i.i, 1163153230
  %_3.i12.i.i = icmp ult i32 %_0.i3.i.i.i, 121
  %or.cond.i.i.i = and i1 %_3.i12.i.i, %210
  br i1 %or.cond.i.i.i, label %_RNvCs76KHTDODLsn_6kernel10valid_note.exit.i.i, label %bb51.i

_RNvCs76KHTDODLsn_6kernel10valid_note.exit.i.i:   ; preds = %bb7.i.i59
; call kernel::checksum
  %_4.i.i.i = tail call fastcc noundef i32 @_RNvCs76KHTDODLsn_6kernel8checksum(i32 noundef %_0.i3.i.i.i) #6
  %_0.i5.i.i.i = load volatile i32, ptr inttoptr (i64 1078018060 to ptr), align 4
  %211 = icmp eq i32 %_4.i.i.i, %_0.i5.i.i.i
  br i1 %211, label %bb10.i.i, label %bb51.i

bb10.i.i:                                         ; preds = %_RNvCs76KHTDODLsn_6kernel10valid_note.exit.i.i
  %_0.i13.i.i = load volatile i32, ptr inttoptr (i64 1078018052 to ptr), align 4
  %_0.i.i.i = add i32 %_0.i13.i.i, 1
  %212 = xor i32 %previous.i.i, 3
  br label %bb13.i.i

bb17.i.i:                                         ; preds = %bb15.i.i
  store volatile i32 1163153230, ptr inttoptr (i64 1078018048 to ptr), align 16384
  store volatile i32 %sequence.sroa.0.0.i.i, ptr inttoptr (i64 1078018052 to ptr), align 4
  store volatile i32 %_48.i, ptr inttoptr (i64 1078018056 to ptr), align 8
  %_2117.not.i.i = icmp eq i32 %len.sroa.0.0.ph, %spec.select294.i
  br i1 %_2117.not.i.i, label %bb25.i.i, label %bb22.preheader.i.i

bb22.preheader.i.i:                               ; preds = %bb17.i.i
  %wide.trip.count.i131.i = zext nneg i32 %_48.i to i64
  br label %bb22.i.i

bb15.i.i:                                         ; preds = %bb15.i.i, %bb13.i.i
  %indvars.iv.i129.i = phi i64 [ 0, %bb13.i.i ], [ %indvars.iv.next.i130.i, %bb15.i.i ]
  %213 = or disjoint i64 %indvars.iv.i129.i, 1078018048
  %_3.i11.i.i = inttoptr i64 %213 to ptr
  store volatile i32 0, ptr %_3.i11.i.i, align 4
  %indvars.iv.next.i130.i = add nuw nsw i64 %indvars.iv.i129.i, 4
  %_12.i.i = icmp samesign ult i64 %indvars.iv.i129.i, 508
  br i1 %_12.i.i, label %bb15.i.i, label %bb17.i.i

bb25.i.i:                                         ; preds = %bb22.i.i, %bb17.i.i
; call kernel::checksum
  %_31.i.i = tail call fastcc noundef i32 @_RNvCs76KHTDODLsn_6kernel8checksum(i32 noundef %_48.i) #6
  store volatile i32 %_31.i.i, ptr inttoptr (i64 1078018060 to ptr), align 4
; call kernel::transfer
  %_32.i.i60 = tail call fastcc noundef zeroext i1 @_RNvCs76KHTDODLsn_6kernel8transfer(i32 noundef range(i32 0, 167788544) %_0.sroa.0.0.i, i32 noundef 1, i32 noundef %target.sroa.0.0.i.i) #6
  br i1 %_32.i.i60, label %_RNvCs76KHTDODLsn_6kernel9save_note.exit.i, label %bb51.i

bb22.i.i:                                         ; preds = %bb22.i.i, %bb22.preheader.i.i
  %indvars.iv21.i.i = phi i64 [ 0, %bb22.preheader.i.i ], [ %indvars.iv.next22.i.i, %bb22.i.i ]
  %214 = add nuw nsw i64 %indvars.iv21.i.i, 1078018064
  %215 = trunc nuw nsw i64 %indvars.iv21.i.i to i32
  %_27.i.i = add i32 %_46.i, %215
  %216 = zext i32 %_27.i.i to i64
  %_3.i.i132.i = inttoptr i64 %216 to ptr
  %_0.i14.i.i = load volatile i8, ptr %_3.i.i132.i, align 1
  %_3.i9.i.i = inttoptr i64 %214 to ptr
  store volatile i8 %_0.i14.i.i, ptr %_3.i9.i.i, align 1
  %indvars.iv.next22.i.i = add nuw nsw i64 %indvars.iv21.i.i, 1
  %exitcond.not.i133.i = icmp eq i64 %indvars.iv.next22.i.i, %wide.trip.count.i131.i
  br i1 %exitcond.not.i133.i, label %bb25.i.i, label %bb22.i.i

_RNvCs76KHTDODLsn_6kernel9save_note.exit.i:       ; preds = %bb25.i.i
; call kernel::transfer
  %217 = tail call fastcc noundef zeroext i1 @_RNvCs76KHTDODLsn_6kernel8transfer(i32 noundef range(i32 0, 167788544) %_0.sroa.0.0.i, i32 noundef 4, i32 noundef 0) #6
  br i1 %217, label %bb50.i, label %bb51.i

bb1.i148.i:                                       ; preds = %bb4.i142.i
  %indvars.iv.next.i149.i = add nuw nsw i64 %indvars.iv.i138.i, 1
  %exitcond.not.i150.i = icmp eq i64 %indvars.iv.next.i149.i, %wide.trip.count.i
  br i1 %exitcond.not.i150.i, label %_RNvCs76KHTDODLsn_6kernel9same_word.exit155.i, label %bb2.i137.i

bb2.i137.i:                                       ; preds = %bb53.i, %bb1.i148.i
  %indvars.iv.i138.i = phi i64 [ %indvars.iv.next.i149.i, %bb1.i148.i ], [ 0, %bb53.i ]
  %_7.i139.i = add nuw i64 %indvars.iv.i138.i, 65840
  %218 = and i64 %_7.i139.i, 4294967295
  %_3.i4.i140.i = inttoptr i64 %218 to ptr
  %_0.i11.i141.i = load volatile i8, ptr %_3.i4.i140.i, align 1
  %219 = icmp eq i8 %_0.i11.i141.i, 0
  br i1 %219, label %bb2.i71.i.i.preheader, label %bb4.i142.i

bb4.i142.i:                                       ; preds = %bb2.i137.i
  %_11.i143.i = add nuw i64 %indvars.iv.i138.i, 1077940224
  %220 = and i64 %_11.i143.i, 4294967295
  %_3.i.i144.i = inttoptr i64 %220 to ptr
  %_0.i12.i145.i = load volatile i8, ptr %_3.i.i144.i, align 1
  %_9.not.i146.i = icmp eq i8 %_0.i11.i141.i, %_0.i12.i145.i
  br i1 %_9.not.i146.i, label %bb1.i148.i, label %bb2.i71.i.i.preheader

_RNvCs76KHTDODLsn_6kernel9same_word.exit155.i:    ; preds = %bb1.i148.i
  %_15.i152.i = add i32 %len.sroa.0.0.ph, 65840
  %221 = zext i32 %_15.i152.i to i64
  %_3.i7.i153.i = inttoptr i64 %221 to ptr
  %_0.i10.i154.i = load volatile i8, ptr %_3.i7.i153.i, align 1
  %222 = icmp eq i8 %_0.i10.i154.i, 0
  br i1 %222, label %bb56.i, label %bb2.i71.i.i.preheader

bb2.i71.i.i.preheader:                            ; preds = %bb4.i142.i, %bb2.i137.i, %_RNvCs76KHTDODLsn_6kernel9same_word.exit155.i
  br label %bb2.i71.i.i

bb7.i156.i:                                       ; preds = %bb4.i76.i.i, %bb2.i71.i.i, %_RNvCs76KHTDODLsn_6kernel9same_word.exit89.i.i, %bb53.i
  br i1 %_413.not.i61.i, label %bb9.i.i.i, label %bb2.preheader.i.i.i

bb2.preheader.i.i.i:                              ; preds = %bb7.i156.i
  %wide.trip.count.i.i.i = zext i32 %word.sroa.0.0.lcssa290.i to i64
  br label %bb2.i.i.i

bb1.i.i172.i:                                     ; preds = %bb4.i.i.i
  %indvars.iv.next.i.i.i = add nuw nsw i64 %indvars.iv.i.i.i, 1
  %exitcond.not.i.i.i = icmp eq i64 %indvars.iv.next.i.i.i, %wide.trip.count.i.i.i
  br i1 %exitcond.not.i.i.i, label %bb9.i.i.i, label %bb2.i.i.i

bb9.i.i.i:                                        ; preds = %bb1.i.i172.i, %bb7.i156.i
  %_15.i.i.i = add i32 %word.sroa.0.0.lcssa290.i, 65938
  %223 = zext i32 %_15.i.i.i to i64
  %_3.i7.i.i.i = inttoptr i64 %223 to ptr
  %_0.i10.i.i.i = load volatile i8, ptr %_3.i7.i.i.i, align 1
  %224 = icmp eq i8 %_0.i10.i.i.i, 0
  br label %_RNvCs76KHTDODLsn_6kernel9same_word.exit.i.i

bb2.i.i.i:                                        ; preds = %bb1.i.i172.i, %bb2.preheader.i.i.i
  %indvars.iv.i.i.i = phi i64 [ 0, %bb2.preheader.i.i.i ], [ %indvars.iv.next.i.i.i, %bb1.i.i172.i ]
  %_7.i.i.i = add nuw nsw i64 %indvars.iv.i.i.i, 65938
  %225 = and i64 %_7.i.i.i, 4294967295
  %_3.i4.i.i.i = inttoptr i64 %225 to ptr
  %_0.i11.i.i.i = load volatile i8, ptr %_3.i4.i.i.i, align 1
  %226 = icmp eq i8 %_0.i11.i.i.i, 0
  br i1 %226, label %_RNvCs76KHTDODLsn_6kernel9same_word.exit.i.i, label %bb4.i.i.i

bb4.i.i.i:                                        ; preds = %bb2.i.i.i
  %_11.i.i.i = add nuw nsw i64 %indvars.iv.i.i.i, 1077940224
  %227 = and i64 %_11.i.i.i, 4294967295
  %_3.i.i.i.i = inttoptr i64 %227 to ptr
  %_0.i12.i.i.i = load volatile i8, ptr %_3.i.i.i.i, align 1
  %_9.not.i.i.i = icmp eq i8 %_0.i11.i.i.i, %_0.i12.i.i.i
  br i1 %_9.not.i.i.i, label %bb1.i.i172.i, label %_RNvCs76KHTDODLsn_6kernel9same_word.exit.i.i

_RNvCs76KHTDODLsn_6kernel9same_word.exit.i.i:     ; preds = %bb4.i.i.i, %bb2.i.i.i, %bb9.i.i.i
  %_0.sroa.0.0.off0.i.i.i = phi i1 [ %224, %bb9.i.i.i ], [ false, %bb2.i.i.i ], [ false, %bb4.i.i.i ]
  br i1 %_413.not.i61.i, label %bb9.i41.i.i, label %bb2.preheader.i25.i.i

bb2.preheader.i25.i.i:                            ; preds = %_RNvCs76KHTDODLsn_6kernel9same_word.exit.i.i
  %wide.trip.count.i26.i.i = zext i32 %word.sroa.0.0.lcssa290.i to i64
  br label %bb2.i27.i.i

bb1.i38.i.i:                                      ; preds = %bb4.i32.i.i
  %indvars.iv.next.i39.i.i = add nuw nsw i64 %indvars.iv.i28.i.i, 1
  %exitcond.not.i40.i.i = icmp eq i64 %indvars.iv.next.i39.i.i, %wide.trip.count.i26.i.i
  br i1 %exitcond.not.i40.i.i, label %bb9.i41.i.i, label %bb2.i27.i.i

bb9.i41.i.i:                                      ; preds = %bb1.i38.i.i, %_RNvCs76KHTDODLsn_6kernel9same_word.exit.i.i
  %_15.i42.i.i = add i32 %word.sroa.0.0.lcssa290.i, 65941
  %228 = zext i32 %_15.i42.i.i to i64
  %_3.i7.i43.i.i = inttoptr i64 %228 to ptr
  %_0.i10.i44.i.i = load volatile i8, ptr %_3.i7.i43.i.i, align 1
  %229 = icmp eq i8 %_0.i10.i44.i.i, 0
  br label %_RNvCs76KHTDODLsn_6kernel9same_word.exit45.i.i

bb2.i27.i.i:                                      ; preds = %bb1.i38.i.i, %bb2.preheader.i25.i.i
  %indvars.iv.i28.i.i = phi i64 [ 0, %bb2.preheader.i25.i.i ], [ %indvars.iv.next.i39.i.i, %bb1.i38.i.i ]
  %_7.i29.i.i = add nuw nsw i64 %indvars.iv.i28.i.i, 65941
  %230 = and i64 %_7.i29.i.i, 4294967295
  %_3.i4.i30.i.i = inttoptr i64 %230 to ptr
  %_0.i11.i31.i.i = load volatile i8, ptr %_3.i4.i30.i.i, align 1
  %231 = icmp eq i8 %_0.i11.i31.i.i, 0
  br i1 %231, label %_RNvCs76KHTDODLsn_6kernel9same_word.exit45.i.i, label %bb4.i32.i.i

bb4.i32.i.i:                                      ; preds = %bb2.i27.i.i
  %_11.i33.i.i = add nuw nsw i64 %indvars.iv.i28.i.i, 1077940224
  %232 = and i64 %_11.i33.i.i, 4294967295
  %_3.i.i34.i.i = inttoptr i64 %232 to ptr
  %_0.i12.i35.i.i = load volatile i8, ptr %_3.i.i34.i.i, align 1
  %_9.not.i36.i.i = icmp eq i8 %_0.i11.i31.i.i, %_0.i12.i35.i.i
  br i1 %_9.not.i36.i.i, label %bb1.i38.i.i, label %_RNvCs76KHTDODLsn_6kernel9same_word.exit45.i.i

_RNvCs76KHTDODLsn_6kernel9same_word.exit45.i.i:   ; preds = %bb4.i32.i.i, %bb2.i27.i.i, %bb9.i41.i.i
  %_0.sroa.0.0.off0.i37.i.i = phi i1 [ %229, %bb9.i41.i.i ], [ false, %bb2.i27.i.i ], [ false, %bb4.i32.i.i ]
  br i1 %_413.not.i61.i, label %bb9.i63.i.i, label %bb2.preheader.i47.i.i

bb2.preheader.i47.i.i:                            ; preds = %_RNvCs76KHTDODLsn_6kernel9same_word.exit45.i.i
  %wide.trip.count.i48.i.i = zext i32 %word.sroa.0.0.lcssa290.i to i64
  br label %bb2.i49.i.i

bb1.i60.i.i:                                      ; preds = %bb4.i54.i.i
  %indvars.iv.next.i61.i.i = add nuw nsw i64 %indvars.iv.i50.i.i, 1
  %exitcond.not.i62.i.i = icmp eq i64 %indvars.iv.next.i61.i.i, %wide.trip.count.i48.i.i
  br i1 %exitcond.not.i62.i.i, label %bb9.i63.i.i, label %bb2.i49.i.i

bb9.i63.i.i:                                      ; preds = %bb1.i60.i.i, %_RNvCs76KHTDODLsn_6kernel9same_word.exit45.i.i
  %_15.i64.i.i = add i32 %word.sroa.0.0.lcssa290.i, 65944
  %233 = zext i32 %_15.i64.i.i to i64
  %_3.i7.i65.i.i = inttoptr i64 %233 to ptr
  %_0.i10.i66.i.i = load volatile i8, ptr %_3.i7.i65.i.i, align 1
  %234 = icmp eq i8 %_0.i10.i66.i.i, 0
  br label %_RNvCs76KHTDODLsn_6kernel9same_word.exit67.i.i

bb2.i49.i.i:                                      ; preds = %bb1.i60.i.i, %bb2.preheader.i47.i.i
  %indvars.iv.i50.i.i = phi i64 [ 0, %bb2.preheader.i47.i.i ], [ %indvars.iv.next.i61.i.i, %bb1.i60.i.i ]
  %_7.i51.i.i = add nuw nsw i64 %indvars.iv.i50.i.i, 65944
  %235 = and i64 %_7.i51.i.i, 4294967295
  %_3.i4.i52.i.i = inttoptr i64 %235 to ptr
  %_0.i11.i53.i.i = load volatile i8, ptr %_3.i4.i52.i.i, align 1
  %236 = icmp eq i8 %_0.i11.i53.i.i, 0
  br i1 %236, label %_RNvCs76KHTDODLsn_6kernel9same_word.exit67.i.i, label %bb4.i54.i.i

bb4.i54.i.i:                                      ; preds = %bb2.i49.i.i
  %_11.i55.i.i = add nuw nsw i64 %indvars.iv.i50.i.i, 1077940224
  %237 = and i64 %_11.i55.i.i, 4294967295
  %_3.i.i56.i.i = inttoptr i64 %237 to ptr
  %_0.i12.i57.i.i = load volatile i8, ptr %_3.i.i56.i.i, align 1
  %_9.not.i58.i.i = icmp eq i8 %_0.i11.i53.i.i, %_0.i12.i57.i.i
  br i1 %_9.not.i58.i.i, label %bb1.i60.i.i, label %_RNvCs76KHTDODLsn_6kernel9same_word.exit67.i.i

_RNvCs76KHTDODLsn_6kernel9same_word.exit67.i.i:   ; preds = %bb4.i54.i.i, %bb2.i49.i.i, %bb9.i63.i.i
  %_0.sroa.0.0.off0.i59.i.i = phi i1 [ %234, %bb9.i63.i.i ], [ false, %bb2.i49.i.i ], [ false, %bb4.i54.i.i ]
  %brmerge.i.i = or i1 %_0.sroa.0.0.off0.i.i.i, %_0.sroa.0.0.off0.i37.i.i
  %brmerge1.i.i = or i1 %brmerge.i.i, %_0.sroa.0.0.off0.i59.i.i
  br i1 %brmerge1.i.i, label %bb14.preheader.i.i, label %bb62.i

bb14.preheader.i.i:                               ; preds = %_RNvCs76KHTDODLsn_6kernel9same_word.exit67.i.i
  %_12207.i.i = icmp ult i32 %spec.select294.i, %len.sroa.0.0.ph
  br i1 %_12207.i.i, label %bb15.preheader.i.i, label %bb20.i.i

bb15.preheader.i.i:                               ; preds = %bb14.preheader.i.i
  %238 = zext i32 %spec.select294.i to i64
  br label %bb15.i166.i

bb1.i82.i.i:                                      ; preds = %bb4.i76.i.i
  %indvars.iv.next.i83.i.i = add nuw nsw i64 %indvars.iv.i72.i.i, 1
  %exitcond.not.i84.i.i = icmp eq i64 %indvars.iv.next.i83.i.i, %wide.trip.count.i
  br i1 %exitcond.not.i84.i.i, label %_RNvCs76KHTDODLsn_6kernel9same_word.exit89.i.i, label %bb2.i71.i.i

bb2.i71.i.i:                                      ; preds = %bb2.i71.i.i.preheader, %bb1.i82.i.i
  %indvars.iv.i72.i.i = phi i64 [ %indvars.iv.next.i83.i.i, %bb1.i82.i.i ], [ 0, %bb2.i71.i.i.preheader ]
  %_7.i73.i.i = add nuw i64 %indvars.iv.i72.i.i, 65934
  %239 = and i64 %_7.i73.i.i, 4294967295
  %_3.i4.i74.i.i = inttoptr i64 %239 to ptr
  %_0.i11.i75.i.i = load volatile i8, ptr %_3.i4.i74.i.i, align 1
  %240 = icmp eq i8 %_0.i11.i75.i.i, 0
  br i1 %240, label %bb7.i156.i, label %bb4.i76.i.i

bb4.i76.i.i:                                      ; preds = %bb2.i71.i.i
  %_11.i77.i.i = add nuw i64 %indvars.iv.i72.i.i, 1077940224
  %241 = and i64 %_11.i77.i.i, 4294967295
  %_3.i.i78.i.i = inttoptr i64 %241 to ptr
  %_0.i12.i79.i.i = load volatile i8, ptr %_3.i.i78.i.i, align 1
  %_9.not.i80.i.i = icmp eq i8 %_0.i11.i75.i.i, %_0.i12.i79.i.i
  br i1 %_9.not.i80.i.i, label %bb1.i82.i.i, label %bb7.i156.i

_RNvCs76KHTDODLsn_6kernel9same_word.exit89.i.i:   ; preds = %bb1.i82.i.i
  %_15.i86.i.i = add i32 %len.sroa.0.0.ph, 65934
  %242 = zext i32 %_15.i86.i.i to i64
  %_3.i7.i87.i.i = inttoptr i64 %242 to ptr
  %_0.i10.i88.i.i = load volatile i8, ptr %_3.i7.i87.i.i, align 1
  %243 = icmp eq i8 %_0.i10.i88.i.i, 0
  br i1 %243, label %bb1.i90.i.i, label %bb7.i156.i

bb1.i90.i.i:                                      ; preds = %_RNvCs76KHTDODLsn_6kernel9same_word.exit89.i.i, %bb1.i90.i.i
  %_0.i1.i.i173.i = load volatile i32, ptr inttoptr (i64 150994968 to ptr), align 8
  %_2.i91.i.i = and i32 %_0.i1.i.i173.i, 32
  %244 = icmp eq i32 %_2.i91.i.i, 0
  br i1 %244, label %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i174.i, label %bb1.i90.i.i

_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i174.i:   ; preds = %bb1.i90.i.i
  store volatile i32 47, ptr inttoptr (i64 150994944 to ptr), align 16777216
  %_0.i93.i.i = load volatile i32, ptr inttoptr (i64 1077942272 to ptr), align 2048
; call kernel::print_bytes
  tail call fastcc void @_RNvCs76KHTDODLsn_6kernel11print_bytes(i32 noundef 1077942276, i32 noundef %_0.i93.i.i) #6
  br label %bb17

bb15.i166.i:                                      ; preds = %bb17.i169.i, %bb15.preheader.i.i
  %indvars.iv.i167.i = phi i64 [ %238, %bb15.preheader.i.i ], [ %indvars.iv.next.i170.i, %bb17.i169.i ]
  %_15.i168.i = add nuw nsw i64 %indvars.iv.i167.i, 1077940224
  %245 = and i64 %_15.i168.i, 4294967295
  %_3.i20.i.i = inttoptr i64 %245 to ptr
  %_0.i94.i.i = load volatile i8, ptr %_3.i20.i.i, align 1
  %246 = icmp eq i8 %_0.i94.i.i, 32
  br i1 %246, label %bb17.i169.i, label %bb20.loopexit.split.loop.exit.i.i

bb20.loopexit.split.loop.exit.i.i:                ; preds = %bb15.i166.i
  %247 = trunc nuw i64 %indvars.iv.i167.i to i32
  br label %bb20.i.i

bb20.i.i:                                         ; preds = %bb17.i169.i, %bb20.loopexit.split.loop.exit.i.i, %bb14.preheader.i.i
  %arg.sroa.0.0.lcssa.i.i = phi i32 [ %spec.select294.i, %bb14.preheader.i.i ], [ %247, %bb20.loopexit.split.loop.exit.i.i ], [ %len.sroa.0.0.ph, %bb17.i169.i ]
  %_17.i.i = icmp eq i32 %arg.sroa.0.0.lcssa.i.i, %len.sroa.0.0.ph
  %or.cond.i158.i = and i1 %_0.sroa.0.0.off0.i.i.i, %_17.i.i
  br i1 %or.cond.i158.i, label %bb22.i165.i, label %bb25.i159.i

bb17.i169.i:                                      ; preds = %bb15.i166.i
  %indvars.iv.next.i170.i = add nuw nsw i64 %indvars.iv.i167.i, 1
  %lftr.wideiv.i.i = trunc i64 %indvars.iv.next.i170.i to i32
  %exitcond.not.i171.i = icmp eq i32 %len.sroa.0.0.ph, %lftr.wideiv.i.i
  br i1 %exitcond.not.i171.i, label %bb20.i.i, label %bb15.i166.i

bb25.i159.i:                                      ; preds = %bb20.i.i
  %or.cond2.i.i51 = and i1 %_0.sroa.0.0.off0.i59.i.i, %_17.i.i
  br i1 %or.cond2.i.i51, label %bb27.i.i, label %bb30.i.i52

bb22.i165.i:                                      ; preds = %bb20.i.i
  store volatile i32 0, ptr inttoptr (i64 1077942272 to ptr), align 2048
  br label %bb17

bb30.i.i52:                                       ; preds = %bb25.i159.i
  %_24.i.i = add i32 %arg.sroa.0.0.lcssa.i.i, 1077940224
  %_26.i.i = sub i32 %len.sroa.0.0.ph, %arg.sroa.0.0.lcssa.i.i
  %248 = icmp eq i32 %_26.i.i, 0
  br i1 %248, label %bb4.i96.i.i, label %bb1.i95.i.i

bb4.i96.i.i:                                      ; preds = %bb1.i95.i.i, %bb30.i.i52
  %_0.i54.i.i.i = load volatile i32, ptr inttoptr (i64 1077942272 to ptr), align 2048
  %_5.i.i.i = icmp ugt i32 %_0.i54.i.i.i, 160
  br i1 %_5.i.i.i, label %bb33.i.i, label %bb7.i.i.i

bb1.i95.i.i:                                      ; preds = %bb30.i.i52
  %249 = zext i32 %_24.i.i to i64
  %_3.i49.i.i.i = inttoptr i64 %249 to ptr
  %_0.i55.i.i.i = load volatile i8, ptr %_3.i49.i.i.i, align 1
  %250 = icmp eq i8 %_0.i55.i.i.i, 47
  br i1 %250, label %bb13.preheader.preheader.i.i.i, label %bb4.i96.i.i

bb10.i.i.i:                                       ; preds = %bb2.i.i.i.i, %bb7.i.i.i
  br i1 %248, label %bb34.i.i, label %bb13.preheader.preheader.i.i.i

bb13.preheader.preheader.i.i.i:                   ; preds = %bb10.i.i.i, %bb1.i95.i.i
  %used.sroa.0.0104.i.i.i = phi i32 [ %_0.i54.i.i.i, %bb10.i.i.i ], [ 0, %bb1.i95.i.i ]
  %251 = zext i32 %_26.i.i to i64
  br label %bb13.preheader.i.i.i

bb7.i.i.i:                                        ; preds = %bb4.i96.i.i
  %_56.not.i.i.i.i = icmp eq i32 %_0.i54.i.i.i, 0
  br i1 %_56.not.i.i.i.i, label %bb10.i.i.i, label %bb2.preheader.i.i.i.i

bb2.preheader.i.i.i.i:                            ; preds = %bb7.i.i.i
  %wide.trip.count.i.i.i.i = zext nneg i32 %_0.i54.i.i.i to i64
  br label %bb2.i.i.i.i

bb2.i.i.i.i:                                      ; preds = %bb2.i.i.i.i, %bb2.preheader.i.i.i.i
  %indvars.iv.i.i.i.i = phi i64 [ 0, %bb2.preheader.i.i.i.i ], [ %indvars.iv.next.i.i.i.i, %bb2.i.i.i.i ]
  %_8.i.i.i.i = add nuw nsw i64 %indvars.iv.i.i.i.i, 1077942528
  %_11.i.i.i.i = add nuw nsw i64 %indvars.iv.i.i.i.i, 1077942276
  %_3.i.i.i.i.i = inttoptr i64 %_11.i.i.i.i to ptr
  %_0.i5.i.i.i.i = load volatile i8, ptr %_3.i.i.i.i.i, align 1
  %_3.i4.i.i.i.i = inttoptr i64 %_8.i.i.i.i to ptr
  store volatile i8 %_0.i5.i.i.i.i, ptr %_3.i4.i.i.i.i, align 1
  %indvars.iv.next.i.i.i.i = add nuw nsw i64 %indvars.iv.i.i.i.i, 1
  %exitcond.not.i.i.i.i = icmp eq i64 %indvars.iv.next.i.i.i.i, %wide.trip.count.i.i.i.i
  br i1 %exitcond.not.i.i.i.i, label %bb10.i.i.i, label %bb2.i.i.i.i

bb13.preheader.i.i.i:                             ; preds = %bb11.backedge.i.i.i, %bb13.preheader.preheader.i.i.i
  %used.sroa.0.188.i.i.i = phi i32 [ %used.sroa.0.1.be.i.i.i, %bb11.backedge.i.i.i ], [ %used.sroa.0.0104.i.i.i, %bb13.preheader.preheader.i.i.i ]
  %i.sroa.0.087.i.i.i = phi i32 [ %i.sroa.0.2.lcssa.i.i.i, %bb11.backedge.i.i.i ], [ 0, %bb13.preheader.preheader.i.i.i ]
  %252 = zext i32 %i.sroa.0.087.i.i.i to i64
  %253 = add nuw i32 %i.sroa.0.087.i.i.i, 1
  %umax.i.i = tail call i32 @llvm.umax.i32(i32 %_26.i.i, i32 %253)
  br label %bb14.i.i.i

bb14.i.i.i:                                       ; preds = %bb16.i.i.i, %bb13.preheader.i.i.i
  %indvars.iv222.i.i = phi i64 [ %indvars.iv.next223.i.i, %bb16.i.i.i ], [ %252, %bb13.preheader.i.i.i ]
  %254 = trunc nuw i64 %indvars.iv222.i.i to i32
  %_15.i97.i.i = add i32 %_24.i.i, %254
  %255 = zext i32 %_15.i97.i.i to i64
  %_3.i46.i.i.i = inttoptr i64 %255 to ptr
  %_0.i56.i.i.i = load volatile i8, ptr %_3.i46.i.i.i, align 1
  %256 = icmp eq i8 %_0.i56.i.i.i, 47
  br i1 %256, label %bb16.i.i.i, label %bb19.i.i.i

bb19.i.i.i:                                       ; preds = %bb14.i.i.i
  %_1877.i.i.i = icmp ugt i32 %_26.i.i, %254
  br i1 %_1877.i.i.i, label %bb21.preheader.i.i.i, label %bb26.i.i.i

bb21.preheader.i.i.i:                             ; preds = %bb19.i.i.i
  %257 = and i64 %indvars.iv222.i.i, 4294967295
  br label %bb21.i.i.i

bb16.i.i.i:                                       ; preds = %bb14.i.i.i
  %indvars.iv.next223.i.i = add nuw nsw i64 %indvars.iv222.i.i, 1
  %_12.i.i.i = icmp samesign ult i64 %indvars.iv.next223.i.i, %251
  br i1 %_12.i.i.i, label %bb14.i.i.i, label %bb26.i.i.i

bb21.i.i.i:                                       ; preds = %bb23.i.i.i, %bb21.preheader.i.i.i
  %indvars.iv.i99.i.i = phi i64 [ %257, %bb21.preheader.i.i.i ], [ %indvars.iv.next.i100.i.i, %bb23.i.i.i ]
  %258 = trunc nuw i64 %indvars.iv.i99.i.i to i32
  %_21.i.i.i = add i32 %_24.i.i, %258
  %259 = zext i32 %_21.i.i.i to i64
  %_3.i43.i.i.i = inttoptr i64 %259 to ptr
  %_0.i57.i.i.i = load volatile i8, ptr %_3.i43.i.i.i, align 1
  %260 = icmp eq i8 %_0.i57.i.i.i, 47
  br i1 %260, label %bb26.i.i.i, label %bb23.i.i.i

bb26.i.i.i:                                       ; preds = %bb16.i.i.i, %bb23.i.i.i, %bb21.i.i.i, %bb19.i.i.i
  %i.sroa.0.1.lcssa.i231.i.i = phi i32 [ %254, %bb19.i.i.i ], [ %254, %bb23.i.i.i ], [ %254, %bb21.i.i.i ], [ %umax.i.i, %bb16.i.i.i ]
  %i.sroa.0.2.lcssa.i.i.i = phi i32 [ %254, %bb19.i.i.i ], [ %_26.i.i, %bb23.i.i.i ], [ %258, %bb21.i.i.i ], [ %umax.i.i, %bb16.i.i.i ]
  %_18.lcssa.i.i.i = phi i1 [ false, %bb19.i.i.i ], [ %260, %bb23.i.i.i ], [ %260, %bb21.i.i.i ], [ false, %bb16.i.i.i ]
  %size.i.i.i = sub i32 %i.sroa.0.2.lcssa.i.i.i, %i.sroa.0.1.lcssa.i231.i.i
  switch i32 %size.i.i.i, label %bb50.i.i.i [
    i32 0, label %bb11.backedge.i.i.i
    i32 1, label %bb28.i.i.i
    i32 2, label %bb33.i.i.i
  ]

bb23.i.i.i:                                       ; preds = %bb21.i.i.i
  %indvars.iv.next.i100.i.i = add nuw nsw i64 %indvars.iv.i99.i.i, 1
  %exitcond.not.i101.i.i = icmp eq i64 %indvars.iv.next.i100.i.i, %251
  br i1 %exitcond.not.i101.i.i, label %bb26.i.i.i, label %bb21.i.i.i

bb28.i.i.i:                                       ; preds = %bb26.i.i.i
  %_26.i.i.i = add i32 %i.sroa.0.1.lcssa.i231.i.i, %_24.i.i
  %261 = zext i32 %_26.i.i.i to i64
  %_3.i40.i.i.i = inttoptr i64 %261 to ptr
  %_0.i58.i.i.i = load volatile i8, ptr %_3.i40.i.i.i, align 1
  %262 = icmp eq i8 %_0.i58.i.i.i, 46
  br i1 %262, label %bb11.backedge.i.i.i, label %bb50.i.i.i

bb11.backedge.i.i.i:                              ; preds = %bb41.i.i.i, %bb62.i.i.i, %_RNvCs76KHTDODLsn_6kernel9copy_path.exit74.i.i.i, %bb44.loopexit.split.loop.exit.i.i.i, %bb38.preheader.i.i.i, %bb28.i.i.i, %bb26.i.i.i
  %used.sroa.0.1.be.i.i.i = phi i32 [ %283, %_RNvCs76KHTDODLsn_6kernel9copy_path.exit74.i.i.i ], [ %used.sroa.0.188.i.i.i, %bb26.i.i.i ], [ %used.sroa.0.188.i.i.i, %bb28.i.i.i ], [ %283, %bb62.i.i.i ], [ 0, %bb38.preheader.i.i.i ], [ %273, %bb44.loopexit.split.loop.exit.i.i.i ], [ 0, %bb41.i.i.i ]
  %_10.i.i.i = icmp ult i32 %i.sroa.0.2.lcssa.i.i.i, %_26.i.i
  br i1 %_10.i.i.i, label %bb13.preheader.i.i.i, label %bb34.i.i

bb33.i.i.i:                                       ; preds = %bb26.i.i.i
  %_28.i.i.i = add i32 %i.sroa.0.1.lcssa.i231.i.i, %_24.i.i
  %263 = zext i32 %_28.i.i.i to i64
  %_3.i37.i.i.i = inttoptr i64 %263 to ptr
  %_0.i59.i.i.i = load volatile i8, ptr %_3.i37.i.i.i, align 1
  %264 = icmp eq i8 %_0.i59.i.i.i, 46
  br i1 %264, label %bb35.i.i.i, label %bb50.i.i.i

bb50.i.i.i:                                       ; preds = %bb35.i.i.i, %bb33.i.i.i, %bb28.i.i.i, %bb26.i.i.i
  %265 = icmp eq i32 %used.sroa.0.188.i.i.i, 0
  br i1 %265, label %bb51.i.i.i, label %bb52.i.i.i

bb35.i.i.i:                                       ; preds = %bb33.i.i.i
  %_30.i.i.i = add i32 %_28.i.i.i, 1
  %266 = zext i32 %_30.i.i.i to i64
  %_3.i34.i.i.i = inttoptr i64 %266 to ptr
  %_0.i60.i.i.i = load volatile i8, ptr %_3.i34.i.i.i, align 1
  %267 = icmp eq i8 %_0.i60.i.i.i, 46
  br i1 %267, label %bb38.preheader.i.i.i, label %bb50.i.i.i

bb38.preheader.i.i.i:                             ; preds = %bb35.i.i.i
  %268 = icmp eq i32 %used.sroa.0.188.i.i.i, 0
  br i1 %268, label %bb11.backedge.i.i.i, label %bb39.preheader.i.i.i

bb39.preheader.i.i.i:                             ; preds = %bb38.preheader.i.i.i
  %269 = zext i32 %used.sroa.0.188.i.i.i to i64
  br label %bb39.i.i.i

bb39.i.i.i:                                       ; preds = %bb41.i.i.i, %bb39.preheader.i.i.i
  %indvars.iv100.i.i.i = phi i64 [ %269, %bb39.preheader.i.i.i ], [ %indvars.iv.next101.i.i.i, %bb41.i.i.i ]
  %_33.i.i.i = add nsw i64 %indvars.iv100.i.i.i, 1077942527
  %270 = and i64 %_33.i.i.i, 4294967295
  %_3.i31.i.i.i = inttoptr i64 %270 to ptr
  %_0.i61.i.i.i = load volatile i8, ptr %_3.i31.i.i.i, align 1
  %271 = icmp eq i8 %_0.i61.i.i.i, 47
  br i1 %271, label %bb44.loopexit.split.loop.exit.i.i.i, label %bb41.i.i.i

bb44.loopexit.split.loop.exit.i.i.i:              ; preds = %bb39.i.i.i
  %272 = trunc nuw i64 %indvars.iv100.i.i.i to i32
  %273 = tail call i32 @llvm.usub.sat.i32(i32 %272, i32 1)
  br label %bb11.backedge.i.i.i

bb41.i.i.i:                                       ; preds = %bb39.i.i.i
  %indvars.iv.next101.i.i.i = add nsw i64 %indvars.iv100.i.i.i, -1
  %274 = and i64 %indvars.iv.next101.i.i.i, 4294967295
  %275 = icmp eq i64 %274, 0
  br i1 %275, label %bb11.backedge.i.i.i, label %bb39.i.i.i

bb51.i.i.i:                                       ; preds = %bb50.i.i.i
  %276 = icmp ugt i32 %size.i.i.i, 160
  br i1 %276, label %bb33.i.i, label %bb2.preheader.i63.i.i.i

bb52.i.i.i:                                       ; preds = %bb50.i.i.i
  %277 = add i32 %used.sroa.0.188.i.i.i, 1
  %278 = add i32 %size.i.i.i, %277
  %279 = icmp ugt i32 %278, 160
  br i1 %279, label %bb33.i.i, label %bb76.i.i.i

bb2.preheader.i63.i.i.i:                          ; preds = %bb76.i.i.i, %bb51.i.i.i
  %used.sroa.0.4.i.i.i = phi i32 [ %277, %bb76.i.i.i ], [ 0, %bb51.i.i.i ]
  %_47.i.i.i = add i32 %i.sroa.0.1.lcssa.i231.i.i, %_24.i.i
  %_48.i.i.i = add i32 %used.sroa.0.4.i.i.i, 1077942528
  %wide.trip.count.i64.i.i.i = zext i32 %size.i.i.i to i64
  br label %bb2.i65.i.i.i

bb2.i65.i.i.i:                                    ; preds = %bb2.i65.i.i.i, %bb2.preheader.i63.i.i.i
  %indvars.iv.i66.i.i.i = phi i64 [ 0, %bb2.preheader.i63.i.i.i ], [ %indvars.iv.next.i72.i.i.i, %bb2.i65.i.i.i ]
  %280 = trunc nuw i64 %indvars.iv.i66.i.i.i to i32
  %_8.i67.i.i.i = add i32 %_48.i.i.i, %280
  %_11.i68.i.i.i = add i32 %_47.i.i.i, %280
  %281 = zext i32 %_11.i68.i.i.i to i64
  %_3.i.i69.i.i.i = inttoptr i64 %281 to ptr
  %_0.i5.i70.i.i.i = load volatile i8, ptr %_3.i.i69.i.i.i, align 1
  %282 = zext i32 %_8.i67.i.i.i to i64
  %_3.i4.i71.i.i.i = inttoptr i64 %282 to ptr
  store volatile i8 %_0.i5.i70.i.i.i, ptr %_3.i4.i71.i.i.i, align 1
  %indvars.iv.next.i72.i.i.i = add nuw nsw i64 %indvars.iv.i66.i.i.i, 1
  %exitcond.not.i73.i.i.i = icmp eq i64 %indvars.iv.next.i72.i.i.i, %wide.trip.count.i64.i.i.i
  br i1 %exitcond.not.i73.i.i.i, label %_RNvCs76KHTDODLsn_6kernel9copy_path.exit74.i.i.i, label %bb2.i65.i.i.i

_RNvCs76KHTDODLsn_6kernel9copy_path.exit74.i.i.i: ; preds = %bb2.i65.i.i.i
  %283 = add i32 %used.sroa.0.4.i.i.i, %size.i.i.i
  br i1 %_18.lcssa.i.i.i, label %bb57.i.i.i, label %bb11.backedge.i.i.i

bb76.i.i.i:                                       ; preds = %bb52.i.i.i
  %_44.i.i.i = add i32 %used.sroa.0.188.i.i.i, 1077942528
  %284 = zext i32 %_44.i.i.i to i64
  %_3.i52.i.i.i = inttoptr i64 %284 to ptr
  store volatile i8 47, ptr %_3.i52.i.i.i, align 1
  br label %bb2.preheader.i63.i.i.i

bb57.i.i.i:                                       ; preds = %_RNvCs76KHTDODLsn_6kernel9copy_path.exit74.i.i.i
; call kernel::scan_directory
  %component.i.i.i = tail call fastcc noundef i32 @_RNvCs76KHTDODLsn_6kernel14scan_directory(i32 noundef %283, i1 noundef zeroext false) #6
  switch i32 %component.i.i.i, label %bb62.i.i.i [
    i32 -1, label %bb33.i.i.loopexit
    i32 0, label %bb33.i.i
  ]

bb62.i.i.i:                                       ; preds = %bb57.i.i.i
  %_55.i.i.i = add i32 %component.i.i.i, 156
  %285 = zext i32 %_55.i.i.i to i64
  %_3.i.i98.i.i = inttoptr i64 %285 to ptr
  %_0.i75.i.i.i = load volatile i8, ptr %_3.i.i98.i.i, align 1
  %286 = icmp eq i8 %_0.i75.i.i.i, 53
  br i1 %286, label %bb11.backedge.i.i.i, label %bb33.i.i

bb27.i.i:                                         ; preds = %bb25.i159.i
  %_0.i24.i.i.i = load volatile i8, ptr inttoptr (i64 65948 to ptr), align 4
  %287 = icmp eq i8 %_0.i24.i.i.i, 0
  br i1 %287, label %bb17, label %bb1.i.preheader.i.i.i

bb1.i.preheader.i.i.i:                            ; preds = %bb27.i.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i.i.i
  %_0.i7.in.i.i.i = phi i8 [ %_0.i2.i.i.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i.i.i ], [ %_0.i24.i.i.i, %bb27.i.i ]
  %address.sroa.0.06.i.i.i = phi i32 [ %289, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i.i.i ], [ 65948, %bb27.i.i ]
  br label %bb1.i.i.i.i

bb1.i.i.i.i:                                      ; preds = %bb1.i.i.i.i, %bb1.i.preheader.i.i.i
  %_0.i1.i.i.i.i = load volatile i32, ptr inttoptr (i64 150994968 to ptr), align 8
  %_2.i.i.i.i = and i32 %_0.i1.i.i.i.i, 32
  %288 = icmp eq i32 %_2.i.i.i.i, 0
  br i1 %288, label %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i.i.i, label %bb1.i.i.i.i

_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i.i.i:    ; preds = %bb1.i.i.i.i
  %_0.i7.i.i.i = zext i8 %_0.i7.in.i.i.i to i32
  store volatile i32 %_0.i7.i.i.i, ptr inttoptr (i64 150994944 to ptr), align 16777216
  %289 = add i32 %address.sroa.0.06.i.i.i, 1
  %290 = zext i32 %289 to i64
  %_3.i.i102.i.i = inttoptr i64 %290 to ptr
  %_0.i2.i.i.i = load volatile i8, ptr %_3.i.i102.i.i, align 1
  %291 = icmp eq i8 %_0.i2.i.i.i, 0
  br i1 %291, label %bb17, label %bb1.i.preheader.i.i.i

bb33.i.i.loopexit:                                ; preds = %bb57.i.i.i
  br label %bb33.i.i

bb33.i.i:                                         ; preds = %bb62.i.i.i, %bb52.i.i.i, %bb51.i.i.i, %bb57.i.i.i, %bb33.i.i.loopexit, %bb4.i96.i.i
  %_0.sroa.7.0.i.ph.i.i = phi i32 [ 65948, %bb57.i.i.i ], [ 66023, %bb4.i96.i.i ], [ 66023, %bb51.i.i.i ], [ 65965, %bb62.i.i.i ], [ 66023, %bb52.i.i.i ], [ 66000, %bb33.i.i.loopexit ]
  %292 = zext nneg i32 %_0.sroa.7.0.i.ph.i.i to i64
  %_3.i3.i.i.i = inttoptr i64 %292 to ptr
  %_0.i24.i103.i.i = load volatile i8, ptr %_3.i3.i.i.i, align 1
  %293 = icmp eq i8 %_0.i24.i103.i.i, 0
  br i1 %293, label %bb17, label %bb1.i.preheader.i104.i.i

bb1.i.preheader.i104.i.i:                         ; preds = %bb33.i.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i110.i.i
  %_0.i7.in.i105.i.i = phi i8 [ %_0.i2.i113.i.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i110.i.i ], [ %_0.i24.i103.i.i, %bb33.i.i ]
  %address.sroa.0.06.i106.i.i = phi i32 [ %295, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i110.i.i ], [ %_0.sroa.7.0.i.ph.i.i, %bb33.i.i ]
  br label %bb1.i.i107.i.i

bb1.i.i107.i.i:                                   ; preds = %bb1.i.i107.i.i, %bb1.i.preheader.i104.i.i
  %_0.i1.i.i108.i.i = load volatile i32, ptr inttoptr (i64 150994968 to ptr), align 8
  %_2.i.i109.i.i = and i32 %_0.i1.i.i108.i.i, 32
  %294 = icmp eq i32 %_2.i.i109.i.i, 0
  br i1 %294, label %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i110.i.i, label %bb1.i.i107.i.i

_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i110.i.i: ; preds = %bb1.i.i107.i.i
  %_0.i7.i111.i.i = zext i8 %_0.i7.in.i105.i.i to i32
  store volatile i32 %_0.i7.i111.i.i, ptr inttoptr (i64 150994944 to ptr), align 16777216
  %295 = add i32 %address.sroa.0.06.i106.i.i, 1
  %296 = zext i32 %295 to i64
  %_3.i.i112.i.i = inttoptr i64 %296 to ptr
  %_0.i2.i113.i.i = load volatile i8, ptr %_3.i.i112.i.i, align 1
  %297 = icmp eq i8 %_0.i2.i113.i.i, 0
  br i1 %297, label %bb17, label %bb1.i.preheader.i104.i.i

bb34.i.i:                                         ; preds = %bb11.backedge.i.i.i, %bb10.i.i.i
  %_0.sroa.7.0.i.i.i = phi i32 [ %_0.i54.i.i.i, %bb10.i.i.i ], [ %used.sroa.0.1.be.i.i.i, %bb11.backedge.i.i.i ]
; call kernel::scan_directory
  %entry.i.i = tail call fastcc noundef i32 @_RNvCs76KHTDODLsn_6kernel14scan_directory(i32 noundef %_0.sroa.7.0.i.i.i, i1 noundef zeroext false) #6
  switch i32 %entry.i.i, label %bb44.i.i55 [
    i32 -1, label %bb37.i.i
    i32 0, label %bb40.i.i54
    i32 1, label %bb43.i.i
  ]

bb37.i.i:                                         ; preds = %bb34.i.i
  %_0.i24.i115.i.i = load volatile i8, ptr inttoptr (i64 66000 to ptr), align 16
  %298 = icmp eq i8 %_0.i24.i115.i.i, 0
  br i1 %298, label %bb17, label %bb1.i.preheader.i116.i.i

bb1.i.preheader.i116.i.i:                         ; preds = %bb37.i.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i122.i.i
  %_0.i7.in.i117.i.i = phi i8 [ %_0.i2.i125.i.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i122.i.i ], [ %_0.i24.i115.i.i, %bb37.i.i ]
  %address.sroa.0.06.i118.i.i = phi i32 [ %300, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i122.i.i ], [ 66000, %bb37.i.i ]
  br label %bb1.i.i119.i.i

bb1.i.i119.i.i:                                   ; preds = %bb1.i.i119.i.i, %bb1.i.preheader.i116.i.i
  %_0.i1.i.i120.i.i = load volatile i32, ptr inttoptr (i64 150994968 to ptr), align 8
  %_2.i.i121.i.i = and i32 %_0.i1.i.i120.i.i, 32
  %299 = icmp eq i32 %_2.i.i121.i.i, 0
  br i1 %299, label %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i122.i.i, label %bb1.i.i119.i.i

_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i122.i.i: ; preds = %bb1.i.i119.i.i
  %_0.i7.i123.i.i = zext i8 %_0.i7.in.i117.i.i to i32
  store volatile i32 %_0.i7.i123.i.i, ptr inttoptr (i64 150994944 to ptr), align 16777216
  %300 = add i32 %address.sroa.0.06.i118.i.i, 1
  %301 = zext i32 %300 to i64
  %_3.i.i124.i.i = inttoptr i64 %301 to ptr
  %_0.i2.i125.i.i = load volatile i8, ptr %_3.i.i124.i.i, align 1
  %302 = icmp eq i8 %_0.i2.i125.i.i, 0
  br i1 %302, label %bb17, label %bb1.i.preheader.i116.i.i

bb40.i.i54:                                       ; preds = %bb34.i.i
  %_0.i24.i127.i.i = load volatile i8, ptr inttoptr (i64 65948 to ptr), align 4
  %303 = icmp eq i8 %_0.i24.i127.i.i, 0
  br i1 %303, label %bb17, label %bb1.i.preheader.i128.i.i

bb1.i.preheader.i128.i.i:                         ; preds = %bb40.i.i54, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i134.i.i
  %_0.i7.in.i129.i.i = phi i8 [ %_0.i2.i137.i.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i134.i.i ], [ %_0.i24.i127.i.i, %bb40.i.i54 ]
  %address.sroa.0.06.i130.i.i = phi i32 [ %305, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i134.i.i ], [ 65948, %bb40.i.i54 ]
  br label %bb1.i.i131.i.i

bb1.i.i131.i.i:                                   ; preds = %bb1.i.i131.i.i, %bb1.i.preheader.i128.i.i
  %_0.i1.i.i132.i.i = load volatile i32, ptr inttoptr (i64 150994968 to ptr), align 8
  %_2.i.i133.i.i = and i32 %_0.i1.i.i132.i.i, 32
  %304 = icmp eq i32 %_2.i.i133.i.i, 0
  br i1 %304, label %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i134.i.i, label %bb1.i.i131.i.i

_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i134.i.i: ; preds = %bb1.i.i131.i.i
  %_0.i7.i135.i.i = zext i8 %_0.i7.in.i129.i.i to i32
  store volatile i32 %_0.i7.i135.i.i, ptr inttoptr (i64 150994944 to ptr), align 16777216
  %305 = add i32 %address.sroa.0.06.i130.i.i, 1
  %306 = zext i32 %305 to i64
  %_3.i.i136.i.i = inttoptr i64 %306 to ptr
  %_0.i2.i137.i.i = load volatile i8, ptr %_3.i.i136.i.i, align 1
  %307 = icmp eq i8 %_0.i2.i137.i.i, 0
  br i1 %307, label %bb17, label %bb1.i.preheader.i128.i.i

bb43.i.i:                                         ; preds = %bb34.i.i
  br i1 %_0.sroa.0.0.off0.i.i.i, label %bb47.i.i, label %bb80.i.i

bb44.i.i55:                                       ; preds = %bb34.i.i
  %_37.i.i = add i32 %entry.i.i, 156
  %308 = zext i32 %_37.i.i to i64
  %_3.i17.i.i = inttoptr i64 %308 to ptr
  %_0.i139.i.i = load volatile i8, ptr %_3.i17.i.i, align 1
  %309 = icmp eq i8 %_0.i139.i.i, 53
  br i1 %_0.sroa.0.0.off0.i.i.i, label %bb46.i.i, label %bb51.i.i

bb80.i.i:                                         ; preds = %bb43.i.i
  br i1 %_0.sroa.0.0.off0.i37.i.i, label %bb53.i.i, label %bb62.i.i

bb62.i.i:                                         ; preds = %bb61.i.i, %bb80.i.i
  %_0.i24.i140.i.i = load volatile i8, ptr inttoptr (i64 65983 to ptr), align 1
  %310 = icmp eq i8 %_0.i24.i140.i.i, 0
  br i1 %310, label %bb17, label %bb1.i.preheader.i141.i.i

bb1.i.preheader.i141.i.i:                         ; preds = %bb62.i.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i147.i.i
  %_0.i7.in.i142.i.i = phi i8 [ %_0.i2.i150.i.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i147.i.i ], [ %_0.i24.i140.i.i, %bb62.i.i ]
  %address.sroa.0.06.i143.i.i = phi i32 [ %312, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i147.i.i ], [ 65983, %bb62.i.i ]
  br label %bb1.i.i144.i.i

bb1.i.i144.i.i:                                   ; preds = %bb1.i.i144.i.i, %bb1.i.preheader.i141.i.i
  %_0.i1.i.i145.i.i = load volatile i32, ptr inttoptr (i64 150994968 to ptr), align 8
  %_2.i.i146.i.i = and i32 %_0.i1.i.i145.i.i, 32
  %311 = icmp eq i32 %_2.i.i146.i.i, 0
  br i1 %311, label %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i147.i.i, label %bb1.i.i144.i.i

_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i147.i.i: ; preds = %bb1.i.i144.i.i
  %_0.i7.i148.i.i = zext i8 %_0.i7.in.i142.i.i to i32
  store volatile i32 %_0.i7.i148.i.i, ptr inttoptr (i64 150994944 to ptr), align 16777216
  %312 = add i32 %address.sroa.0.06.i143.i.i, 1
  %313 = zext i32 %312 to i64
  %_3.i.i149.i.i = inttoptr i64 %313 to ptr
  %_0.i2.i150.i.i = load volatile i8, ptr %_3.i.i149.i.i, align 1
  %314 = icmp eq i8 %_0.i2.i150.i.i, 0
  br i1 %314, label %bb17, label %bb1.i.preheader.i141.i.i

bb53.i.i:                                         ; preds = %bb52.i.i, %bb80.i.i
; call kernel::scan_directory
  %_41.i.i53 = tail call fastcc noundef i32 @_RNvCs76KHTDODLsn_6kernel14scan_directory(i32 noundef %_0.sroa.7.0.i.i.i, i1 noundef zeroext true) #6
  %315 = icmp eq i32 %_41.i.i53, -1
  br i1 %315, label %bb55.i.i, label %bb17

bb47.i.i:                                         ; preds = %bb46.i.i, %bb43.i.i
  %_56.not.i.i.i = icmp eq i32 %_0.sroa.7.0.i.i.i, 0
  br i1 %_56.not.i.i.i, label %_RNvCs76KHTDODLsn_6kernel9copy_path.exit.i.i, label %bb2.preheader.i152.i.i

bb2.preheader.i152.i.i:                           ; preds = %bb47.i.i
  %wide.trip.count.i153.i.i = zext i32 %_0.sroa.7.0.i.i.i to i64
  br label %bb2.i154.i.i

bb2.i154.i.i:                                     ; preds = %bb2.i154.i.i, %bb2.preheader.i152.i.i
  %indvars.iv.i155.i.i = phi i64 [ 0, %bb2.preheader.i152.i.i ], [ %indvars.iv.next.i159.i.i, %bb2.i154.i.i ]
  %_8.i.i.i = add nuw nsw i64 %indvars.iv.i155.i.i, 1077942276
  %_11.i156.i.i = add nuw nsw i64 %indvars.iv.i155.i.i, 1077942528
  %316 = and i64 %_11.i156.i.i, 4294967295
  %_3.i.i157.i.i = inttoptr i64 %316 to ptr
  %_0.i5.i.i160.i = load volatile i8, ptr %_3.i.i157.i.i, align 1
  %317 = and i64 %_8.i.i.i, 4294967295
  %_3.i4.i158.i.i = inttoptr i64 %317 to ptr
  store volatile i8 %_0.i5.i.i160.i, ptr %_3.i4.i158.i.i, align 1
  %indvars.iv.next.i159.i.i = add nuw nsw i64 %indvars.iv.i155.i.i, 1
  %exitcond.not.i160.i.i = icmp eq i64 %indvars.iv.next.i159.i.i, %wide.trip.count.i153.i.i
  br i1 %exitcond.not.i160.i.i, label %_RNvCs76KHTDODLsn_6kernel9copy_path.exit.i.i, label %bb2.i154.i.i

_RNvCs76KHTDODLsn_6kernel9copy_path.exit.i.i:     ; preds = %bb2.i154.i.i, %bb47.i.i
  store volatile i32 %_0.sroa.7.0.i.i.i, ptr inttoptr (i64 1077942272 to ptr), align 2048
  br label %bb17

bb51.i.i:                                         ; preds = %bb44.i.i55
  br i1 %_0.sroa.0.0.off0.i37.i.i, label %bb52.i.i, label %bb61.i.i

bb46.i.i:                                         ; preds = %bb44.i.i55
  br i1 %309, label %bb47.i.i, label %bb49.i.i57

bb61.i.i:                                         ; preds = %bb51.i.i
  br i1 %309, label %bb62.i.i, label %bb63.i.i

bb52.i.i:                                         ; preds = %bb51.i.i
  br i1 %309, label %bb53.i.i, label %bb58.i.i

bb63.i.i:                                         ; preds = %bb61.i.i
  %_49.i.i = add i32 %entry.i.i, 124
; call kernel::octal
  %size.i.i = tail call fastcc noundef i32 @_RNvCs76KHTDODLsn_6kernel5octal(i32 noundef %_49.i.i, i32 noundef 12) #6
  %_51210.not.i.i = icmp eq i32 %size.i.i, 0
  br i1 %_51210.not.i.i, label %bb17, label %bb66.lr.ph.i.i

bb66.lr.ph.i.i:                                   ; preds = %bb63.i.i
  %_55.i.i56 = add i32 %entry.i.i, 512
  %wide.trip.count.i161.i = zext i32 %size.i.i to i64
  br label %bb66.i.i

bb66.i.i:                                         ; preds = %_RNvCs76KHTDODLsn_6kernel8put_byte.exit170.i.i, %bb66.lr.ph.i.i
  %indvars.iv225.i.i = phi i64 [ 0, %bb66.lr.ph.i.i ], [ %indvars.iv.next226.i.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit170.i.i ]
  %318 = trunc nuw i64 %indvars.iv225.i.i to i32
  %_54.i.i = add i32 %_55.i.i56, %318
  %319 = zext i32 %_54.i.i to i64
  %_3.i.i162.i = inttoptr i64 %319 to ptr
  %_0.i161.i.i = load volatile i8, ptr %_3.i.i162.i, align 1
  %_0.i.i163.i = zext i8 %_0.i161.i.i to i32
  %320 = icmp eq i8 %_0.i161.i.i, 10
  br i1 %320, label %bb1.i162.i.i, label %bb1.i166.i.i.preheader

bb1.i162.i.i:                                     ; preds = %bb66.i.i, %bb1.i162.i.i
  %_0.i1.i163.i.i = load volatile i32, ptr inttoptr (i64 150994968 to ptr), align 8
  %_2.i.i164.i = and i32 %_0.i1.i163.i.i, 32
  %321 = icmp eq i32 %_2.i.i164.i, 0
  br i1 %321, label %_RNvCs76KHTDODLsn_6kernel8put_byte.exit165.i.i, label %bb1.i162.i.i

_RNvCs76KHTDODLsn_6kernel8put_byte.exit165.i.i:   ; preds = %bb1.i162.i.i
  store volatile i32 13, ptr inttoptr (i64 150994944 to ptr), align 16777216
  br label %bb1.i166.i.i.preheader

bb1.i166.i.i.preheader:                           ; preds = %_RNvCs76KHTDODLsn_6kernel8put_byte.exit165.i.i, %bb66.i.i
  br label %bb1.i166.i.i

bb1.i166.i.i:                                     ; preds = %bb1.i166.i.i.preheader, %bb1.i166.i.i
  %_0.i1.i167.i.i = load volatile i32, ptr inttoptr (i64 150994968 to ptr), align 8
  %_2.i168.i.i = and i32 %_0.i1.i167.i.i, 32
  %322 = icmp eq i32 %_2.i168.i.i, 0
  br i1 %322, label %_RNvCs76KHTDODLsn_6kernel8put_byte.exit170.i.i, label %bb1.i166.i.i

_RNvCs76KHTDODLsn_6kernel8put_byte.exit170.i.i:   ; preds = %bb1.i166.i.i
  store volatile i32 %_0.i.i163.i, ptr inttoptr (i64 150994944 to ptr), align 16777216
  %indvars.iv.next226.i.i = add nuw nsw i64 %indvars.iv225.i.i, 1
  %exitcond228.not.i.i = icmp eq i64 %indvars.iv.next226.i.i, %wide.trip.count.i161.i
  br i1 %exitcond228.not.i.i, label %bb17, label %bb66.i.i

bb58.i.i:                                         ; preds = %bb52.i.i
; call kernel::print_bytes
  tail call fastcc void @_RNvCs76KHTDODLsn_6kernel11print_bytes(i32 noundef %_24.i.i, i32 noundef %_26.i.i) #6
  br label %bb17

bb55.i.i:                                         ; preds = %bb53.i.i
  %_0.i24.i171.i.i = load volatile i8, ptr inttoptr (i64 66000 to ptr), align 16
  %323 = icmp eq i8 %_0.i24.i171.i.i, 0
  br i1 %323, label %bb17, label %bb1.i.preheader.i172.i.i

bb1.i.preheader.i172.i.i:                         ; preds = %bb55.i.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i178.i.i
  %_0.i7.in.i173.i.i = phi i8 [ %_0.i2.i181.i.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i178.i.i ], [ %_0.i24.i171.i.i, %bb55.i.i ]
  %address.sroa.0.06.i174.i.i = phi i32 [ %325, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i178.i.i ], [ 66000, %bb55.i.i ]
  br label %bb1.i.i175.i.i

bb1.i.i175.i.i:                                   ; preds = %bb1.i.i175.i.i, %bb1.i.preheader.i172.i.i
  %_0.i1.i.i176.i.i = load volatile i32, ptr inttoptr (i64 150994968 to ptr), align 8
  %_2.i.i177.i.i = and i32 %_0.i1.i.i176.i.i, 32
  %324 = icmp eq i32 %_2.i.i177.i.i, 0
  br i1 %324, label %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i178.i.i, label %bb1.i.i175.i.i

_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i178.i.i: ; preds = %bb1.i.i175.i.i
  %_0.i7.i179.i.i = zext i8 %_0.i7.in.i173.i.i to i32
  store volatile i32 %_0.i7.i179.i.i, ptr inttoptr (i64 150994944 to ptr), align 16777216
  %325 = add i32 %address.sroa.0.06.i174.i.i, 1
  %326 = zext i32 %325 to i64
  %_3.i.i180.i.i = inttoptr i64 %326 to ptr
  %_0.i2.i181.i.i = load volatile i8, ptr %_3.i.i180.i.i, align 1
  %327 = icmp eq i8 %_0.i2.i181.i.i, 0
  br i1 %327, label %bb17, label %bb1.i.preheader.i172.i.i

bb49.i.i57:                                       ; preds = %bb46.i.i
  %_0.i24.i183.i.i = load volatile i8, ptr inttoptr (i64 65965 to ptr), align 1
  %328 = icmp eq i8 %_0.i24.i183.i.i, 0
  br i1 %328, label %bb17, label %bb1.i.preheader.i184.i.i

bb1.i.preheader.i184.i.i:                         ; preds = %bb49.i.i57, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i190.i.i
  %_0.i7.in.i185.i.i = phi i8 [ %_0.i2.i193.i.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i190.i.i ], [ %_0.i24.i183.i.i, %bb49.i.i57 ]
  %address.sroa.0.06.i186.i.i = phi i32 [ %330, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i190.i.i ], [ 65965, %bb49.i.i57 ]
  br label %bb1.i.i187.i.i

bb1.i.i187.i.i:                                   ; preds = %bb1.i.i187.i.i, %bb1.i.preheader.i184.i.i
  %_0.i1.i.i188.i.i = load volatile i32, ptr inttoptr (i64 150994968 to ptr), align 8
  %_2.i.i189.i.i = and i32 %_0.i1.i.i188.i.i, 32
  %329 = icmp eq i32 %_2.i.i189.i.i, 0
  br i1 %329, label %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i190.i.i, label %bb1.i.i187.i.i

_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i190.i.i: ; preds = %bb1.i.i187.i.i
  %_0.i7.i191.i.i = zext i8 %_0.i7.in.i185.i.i to i32
  store volatile i32 %_0.i7.i191.i.i, ptr inttoptr (i64 150994944 to ptr), align 16777216
  %330 = add i32 %address.sroa.0.06.i186.i.i, 1
  %331 = zext i32 %330 to i64
  %_3.i.i192.i.i = inttoptr i64 %331 to ptr
  %_0.i2.i193.i.i = load volatile i8, ptr %_3.i.i192.i.i, align 1
  %332 = icmp eq i8 %_0.i2.i193.i.i, 0
  br i1 %332, label %bb17, label %bb1.i.preheader.i184.i.i

bb56.i:                                           ; preds = %_RNvCs76KHTDODLsn_6kernel9same_word.exit155.i
; call kernel::newest
  %active.i = tail call fastcc noundef i32 @_RNvCs76KHTDODLsn_6kernel6newest(i32 noundef range(i32 0, 167788544) %_0.sroa.0.0.i) #6
  switch i32 %active.i, label %bb4.i119 [
    i32 0, label %bb2.i107
    i32 3, label %bb8.i105
  ]

bb2.i107:                                         ; preds = %bb56.i
  %_0.i24.i.i108 = load volatile i8, ptr inttoptr (i64 65748 to ptr), align 4
  %333 = icmp eq i8 %_0.i24.i.i108, 0
  br i1 %333, label %bb17, label %bb1.i.preheader.i.i109

bb1.i.preheader.i.i109:                           ; preds = %bb2.i107, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i.i115
  %_0.i7.in.i.i110 = phi i8 [ %_0.i2.i.i118, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i.i115 ], [ %_0.i24.i.i108, %bb2.i107 ]
  %address.sroa.0.06.i.i111 = phi i32 [ %335, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i.i115 ], [ 65748, %bb2.i107 ]
  br label %bb1.i.i.i112

bb1.i.i.i112:                                     ; preds = %bb1.i.i.i112, %bb1.i.preheader.i.i109
  %_0.i1.i.i.i113 = load volatile i32, ptr inttoptr (i64 150994968 to ptr), align 8
  %_2.i.i.i114 = and i32 %_0.i1.i.i.i113, 32
  %334 = icmp eq i32 %_2.i.i.i114, 0
  br i1 %334, label %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i.i115, label %bb1.i.i.i112

_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i.i115:   ; preds = %bb1.i.i.i112
  %_0.i7.i.i116 = zext i8 %_0.i7.in.i.i110 to i32
  store volatile i32 %_0.i7.i.i116, ptr inttoptr (i64 150994944 to ptr), align 16777216
  %335 = add i32 %address.sroa.0.06.i.i111, 1
  %336 = zext i32 %335 to i64
  %_3.i.i.i117 = inttoptr i64 %336 to ptr
  %_0.i2.i.i118 = load volatile i8, ptr %_3.i.i.i117, align 1
  %337 = icmp eq i8 %_0.i2.i.i118, 0
  br i1 %337, label %bb17, label %bb1.i.preheader.i.i109

bb8.i105:                                         ; preds = %_RNvCs76KHTDODLsn_6kernel10valid_note.exit.i, %bb6.i121, %bb4.i119, %bb56.i
  %_0.i24.i1.i = load volatile i8, ptr inttoptr (i64 65756 to ptr), align 4
  %338 = icmp eq i8 %_0.i24.i1.i, 0
  br i1 %338, label %bb17, label %bb1.i.preheader.i2.i

bb1.i.preheader.i2.i:                             ; preds = %bb8.i105, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i8.i
  %_0.i7.in.i3.i = phi i8 [ %_0.i2.i11.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i8.i ], [ %_0.i24.i1.i, %bb8.i105 ]
  %address.sroa.0.06.i4.i = phi i32 [ %340, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i8.i ], [ 65756, %bb8.i105 ]
  br label %bb1.i.i5.i

bb1.i.i5.i:                                       ; preds = %bb1.i.i5.i, %bb1.i.preheader.i2.i
  %_0.i1.i.i6.i = load volatile i32, ptr inttoptr (i64 150994968 to ptr), align 8
  %_2.i.i7.i = and i32 %_0.i1.i.i6.i, 32
  %339 = icmp eq i32 %_2.i.i7.i, 0
  br i1 %339, label %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i8.i, label %bb1.i.i5.i

_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i8.i:     ; preds = %bb1.i.i5.i
  %_0.i7.i9.i = zext i8 %_0.i7.in.i3.i to i32
  store volatile i32 %_0.i7.i9.i, ptr inttoptr (i64 150994944 to ptr), align 16777216
  %340 = add i32 %address.sroa.0.06.i4.i, 1
  %341 = zext i32 %340 to i64
  %_3.i.i10.i = inttoptr i64 %341 to ptr
  %_0.i2.i11.i = load volatile i8, ptr %_3.i.i10.i, align 1
  %342 = icmp eq i8 %_0.i2.i11.i, 0
  br i1 %342, label %bb17, label %bb1.i.preheader.i2.i

bb4.i119:                                         ; preds = %bb56.i
; call kernel::transfer
  %_4.i120 = tail call fastcc noundef zeroext i1 @_RNvCs76KHTDODLsn_6kernel8transfer(i32 noundef range(i32 0, 167788544) %_0.sroa.0.0.i, i32 noundef 0, i32 noundef %active.i) #6
  br i1 %_4.i120, label %bb6.i121, label %bb8.i105

bb6.i121:                                         ; preds = %bb4.i119
  %_0.i3.i.i = load volatile i32, ptr inttoptr (i64 1078018056 to ptr), align 8
  %_0.i4.i.i = load volatile i32, ptr inttoptr (i64 1078018048 to ptr), align 16384
  %343 = icmp eq i32 %_0.i4.i.i, 1163153230
  %_3.i.i122 = icmp ult i32 %_0.i3.i.i, 121
  %or.cond.i.i123 = and i1 %_3.i.i122, %343
  br i1 %or.cond.i.i123, label %_RNvCs76KHTDODLsn_6kernel10valid_note.exit.i, label %bb8.i105

_RNvCs76KHTDODLsn_6kernel10valid_note.exit.i:     ; preds = %bb6.i121
; call kernel::checksum
  %_4.i.i = tail call fastcc noundef i32 @_RNvCs76KHTDODLsn_6kernel8checksum(i32 noundef %_0.i3.i.i) #6
  %_0.i5.i.i = load volatile i32, ptr inttoptr (i64 1078018060 to ptr), align 4
  %344 = icmp eq i32 %_4.i.i, %_0.i5.i.i
  br i1 %344, label %bb9.i124, label %bb8.i105

bb9.i124:                                         ; preds = %_RNvCs76KHTDODLsn_6kernel10valid_note.exit.i
  %_0.i13.i = load volatile i32, ptr inttoptr (i64 1078018056 to ptr), align 8
; call kernel::print_bytes
  tail call fastcc void @_RNvCs76KHTDODLsn_6kernel11print_bytes(i32 noundef 1078018064, i32 noundef %_0.i13.i) #6
  br label %bb17

bb62.i:                                           ; preds = %_RNvCs76KHTDODLsn_6kernel9same_word.exit67.i.i
  %_0.i24.i175.i = load volatile i8, ptr inttoptr (i64 65790 to ptr), align 2
  %345 = icmp eq i8 %_0.i24.i175.i, 0
  br i1 %345, label %bb17, label %bb1.i.preheader.i176.i

bb1.i.preheader.i176.i:                           ; preds = %bb62.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i182.i
  %_0.i7.in.i177.i = phi i8 [ %_0.i2.i185.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i182.i ], [ %_0.i24.i175.i, %bb62.i ]
  %address.sroa.0.06.i178.i = phi i32 [ %347, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i182.i ], [ 65790, %bb62.i ]
  br label %bb1.i.i179.i

bb1.i.i179.i:                                     ; preds = %bb1.i.i179.i, %bb1.i.preheader.i176.i
  %_0.i1.i.i180.i = load volatile i32, ptr inttoptr (i64 150994968 to ptr), align 8
  %_2.i.i181.i = and i32 %_0.i1.i.i180.i, 32
  %346 = icmp eq i32 %_2.i.i181.i, 0
  br i1 %346, label %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i182.i, label %bb1.i.i179.i

_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i182.i:   ; preds = %bb1.i.i179.i
  %_0.i7.i183.i = zext i8 %_0.i7.in.i177.i to i32
  store volatile i32 %_0.i7.i183.i, ptr inttoptr (i64 150994944 to ptr), align 16777216
  %347 = add i32 %address.sroa.0.06.i178.i, 1
  %348 = zext i32 %347 to i64
  %_3.i.i184.i = inttoptr i64 %348 to ptr
  %_0.i2.i185.i = load volatile i8, ptr %_3.i.i184.i, align 1
  %349 = icmp eq i8 %_0.i2.i185.i, 0
  br i1 %349, label %bb17, label %bb1.i.preheader.i176.i

bb51.i:                                           ; preds = %_RNvCs76KHTDODLsn_6kernel9save_note.exit.i, %bb25.i.i, %_RNvCs76KHTDODLsn_6kernel10valid_note.exit.i.i, %bb7.i.i59, %bb5.i.i, %bb48.i
  %_0.i24.i187.i = load volatile i8, ptr inttoptr (i64 65756 to ptr), align 4
  %350 = icmp eq i8 %_0.i24.i187.i, 0
  br i1 %350, label %bb17, label %bb1.i.preheader.i188.i

bb1.i.preheader.i188.i:                           ; preds = %bb51.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i194.i
  %_0.i7.in.i189.i = phi i8 [ %_0.i2.i197.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i194.i ], [ %_0.i24.i187.i, %bb51.i ]
  %address.sroa.0.06.i190.i = phi i32 [ %352, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i194.i ], [ 65756, %bb51.i ]
  br label %bb1.i.i191.i

bb1.i.i191.i:                                     ; preds = %bb1.i.i191.i, %bb1.i.preheader.i188.i
  %_0.i1.i.i192.i = load volatile i32, ptr inttoptr (i64 150994968 to ptr), align 8
  %_2.i.i193.i = and i32 %_0.i1.i.i192.i, 32
  %351 = icmp eq i32 %_2.i.i193.i, 0
  br i1 %351, label %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i194.i, label %bb1.i.i191.i

_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i194.i:   ; preds = %bb1.i.i191.i
  %_0.i7.i195.i = zext i8 %_0.i7.in.i189.i to i32
  store volatile i32 %_0.i7.i195.i, ptr inttoptr (i64 150994944 to ptr), align 16777216
  %352 = add i32 %address.sroa.0.06.i190.i, 1
  %353 = zext i32 %352 to i64
  %_3.i.i196.i = inttoptr i64 %353 to ptr
  %_0.i2.i197.i = load volatile i8, ptr %_3.i.i196.i, align 1
  %354 = icmp eq i8 %_0.i2.i197.i, 0
  br i1 %354, label %bb17, label %bb1.i.preheader.i188.i

bb50.i:                                           ; preds = %_RNvCs76KHTDODLsn_6kernel9save_note.exit.i
  %_0.i24.i199.i = load volatile i8, ptr inttoptr (i64 65740 to ptr), align 4
  %355 = icmp eq i8 %_0.i24.i199.i, 0
  br i1 %355, label %bb17, label %bb1.i.preheader.i200.i

bb1.i.preheader.i200.i:                           ; preds = %bb50.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i206.i
  %_0.i7.in.i201.i = phi i8 [ %_0.i2.i209.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i206.i ], [ %_0.i24.i199.i, %bb50.i ]
  %address.sroa.0.06.i202.i = phi i32 [ %357, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i206.i ], [ 65740, %bb50.i ]
  br label %bb1.i.i203.i

bb1.i.i203.i:                                     ; preds = %bb1.i.i203.i, %bb1.i.preheader.i200.i
  %_0.i1.i.i204.i = load volatile i32, ptr inttoptr (i64 150994968 to ptr), align 8
  %_2.i.i205.i = and i32 %_0.i1.i.i204.i, 32
  %356 = icmp eq i32 %_2.i.i205.i, 0
  br i1 %356, label %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i206.i, label %bb1.i.i203.i

_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i206.i:   ; preds = %bb1.i.i203.i
  %_0.i7.i207.i = zext i8 %_0.i7.in.i201.i to i32
  store volatile i32 %_0.i7.i207.i, ptr inttoptr (i64 150994944 to ptr), align 16777216
  %357 = add i32 %address.sroa.0.06.i202.i, 1
  %358 = zext i32 %357 to i64
  %_3.i.i208.i = inttoptr i64 %358 to ptr
  %_0.i2.i209.i = load volatile i8, ptr %_3.i.i208.i, align 1
  %359 = icmp eq i8 %_0.i2.i209.i, 0
  br i1 %359, label %bb17, label %bb1.i.preheader.i200.i

bb41.i:                                           ; preds = %bb38.i, %bb37.i
  %_0.i24.i211.i = load volatile i8, ptr inttoptr (i64 65700 to ptr), align 4
  %360 = icmp eq i8 %_0.i24.i211.i, 0
  br i1 %360, label %bb17, label %bb1.i.preheader.i212.i

bb1.i.preheader.i212.i:                           ; preds = %bb41.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i218.i
  %_0.i7.in.i213.i = phi i8 [ %_0.i2.i221.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i218.i ], [ %_0.i24.i211.i, %bb41.i ]
  %address.sroa.0.06.i214.i = phi i32 [ %362, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i218.i ], [ 65700, %bb41.i ]
  br label %bb1.i.i215.i

bb1.i.i215.i:                                     ; preds = %bb1.i.i215.i, %bb1.i.preheader.i212.i
  %_0.i1.i.i216.i = load volatile i32, ptr inttoptr (i64 150994968 to ptr), align 8
  %_2.i.i217.i = and i32 %_0.i1.i.i216.i, 32
  %361 = icmp eq i32 %_2.i.i217.i, 0
  br i1 %361, label %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i218.i, label %bb1.i.i215.i

_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i218.i:   ; preds = %bb1.i.i215.i
  %_0.i7.i219.i = zext i8 %_0.i7.in.i213.i to i32
  store volatile i32 %_0.i7.i219.i, ptr inttoptr (i64 150994944 to ptr), align 16777216
  %362 = add i32 %address.sroa.0.06.i214.i, 1
  %363 = zext i32 %362 to i64
  %_3.i.i220.i = inttoptr i64 %363 to ptr
  %_0.i2.i221.i = load volatile i8, ptr %_3.i.i220.i, align 1
  %364 = icmp eq i8 %_0.i2.i221.i, 0
  br i1 %364, label %bb17, label %bb1.i.preheader.i212.i

bb38.i:                                           ; preds = %bb37.i
  %_0.i223.i = load volatile i32, ptr %_2.i23.i, align 4
  %365 = icmp eq i32 %_0.i223.i, 15
  br i1 %365, label %bb42.i, label %bb41.i

bb42.i:                                           ; preds = %bb38.i
  %_0.i24.i224.i = load volatile i8, ptr inttoptr (i64 65666 to ptr), align 2
  %366 = icmp eq i8 %_0.i24.i224.i, 0
  br i1 %366, label %bb17, label %bb1.i.preheader.i225.i

bb1.i.preheader.i225.i:                           ; preds = %bb42.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i231.i
  %_0.i7.in.i226.i = phi i8 [ %_0.i2.i234.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i231.i ], [ %_0.i24.i224.i, %bb42.i ]
  %address.sroa.0.06.i227.i = phi i32 [ %368, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i231.i ], [ 65666, %bb42.i ]
  br label %bb1.i.i228.i

bb1.i.i228.i:                                     ; preds = %bb1.i.i228.i, %bb1.i.preheader.i225.i
  %_0.i1.i.i229.i = load volatile i32, ptr inttoptr (i64 150994968 to ptr), align 8
  %_2.i.i230.i = and i32 %_0.i1.i.i229.i, 32
  %367 = icmp eq i32 %_2.i.i230.i, 0
  br i1 %367, label %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i231.i, label %bb1.i.i228.i

_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i231.i:   ; preds = %bb1.i.i228.i
  %_0.i7.i232.i = zext i8 %_0.i7.in.i226.i to i32
  store volatile i32 %_0.i7.i232.i, ptr inttoptr (i64 150994944 to ptr), align 16777216
  %368 = add i32 %address.sroa.0.06.i227.i, 1
  %369 = zext i32 %368 to i64
  %_3.i.i233.i = inttoptr i64 %369 to ptr
  %_0.i2.i234.i = load volatile i8, ptr %_3.i.i233.i, align 1
  %370 = icmp eq i8 %_0.i2.i234.i, 0
  br i1 %370, label %bb17, label %bb1.i.preheader.i225.i

bb14:                                             ; preds = %_RNvCs76KHTDODLsn_6kernel3say.exit42
  %_0.i24.i63 = load volatile i8, ptr inttoptr (i64 65774 to ptr), align 2
  %371 = icmp eq i8 %_0.i24.i63, 0
  br i1 %371, label %bb17, label %bb1.i.preheader.i64

bb1.i.preheader.i64:                              ; preds = %bb14, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i70
  %_0.i7.in.i65 = phi i8 [ %_0.i2.i73, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i70 ], [ %_0.i24.i63, %bb14 ]
  %address.sroa.0.06.i66 = phi i32 [ %373, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i70 ], [ 65774, %bb14 ]
  br label %bb1.i.i67

bb1.i.i67:                                        ; preds = %bb1.i.i67, %bb1.i.preheader.i64
  %_0.i1.i.i68 = load volatile i32, ptr inttoptr (i64 150994968 to ptr), align 8
  %_2.i.i69 = and i32 %_0.i1.i.i68, 32
  %372 = icmp eq i32 %_2.i.i69, 0
  br i1 %372, label %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i70, label %bb1.i.i67

_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i70:      ; preds = %bb1.i.i67
  %_0.i7.i71 = zext i8 %_0.i7.in.i65 to i32
  store volatile i32 %_0.i7.i71, ptr inttoptr (i64 150994944 to ptr), align 16777216
  %373 = add i32 %address.sroa.0.06.i66, 1
  %374 = zext i32 %373 to i64
  %_3.i.i72 = inttoptr i64 %374 to ptr
  %_0.i2.i73 = load volatile i8, ptr %_3.i.i72, align 1
  %375 = icmp eq i8 %_0.i2.i73, 0
  br i1 %375, label %bb17, label %bb1.i.preheader.i64

bb17:                                             ; preds = %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i56.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i24.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i.i137, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i231.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i218.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i.i115, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i8.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i182.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i134.i.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i122.i.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit170.i.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i147.i.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i178.i.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i190.i.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i110.i.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i.i.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i206.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i194.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i70, %bb14, %bb42.i, %bb41.i, %bb50.i, %bb51.i, %bb62.i, %bb49.i.i57, %bb55.i.i, %bb58.i.i, %bb63.i.i, %_RNvCs76KHTDODLsn_6kernel9copy_path.exit.i.i, %bb53.i.i, %bb62.i.i, %bb40.i.i54, %bb37.i.i, %bb33.i.i, %bb27.i.i, %bb22.i165.i, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i174.i, %bb32.i, %bb21.i, %bb15.i, %bb15, %bb2.i130, %_RNvCs76KHTDODLsn_6kernel3say.exit16.i, %bb2.i107, %bb8.i105, %bb9.i124
  %_0.i24.i76 = load volatile i8, ptr inttoptr (i64 65560 to ptr), align 8
  %376 = icmp eq i8 %_0.i24.i76, 0
  br i1 %376, label %bb6.outer.backedge, label %bb1.i.preheader.i77

bb1.i.preheader.i77:                              ; preds = %bb17, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i83
  %_0.i7.in.i78 = phi i8 [ %_0.i2.i86, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i83 ], [ %_0.i24.i76, %bb17 ]
  %address.sroa.0.06.i79 = phi i32 [ %378, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i83 ], [ 65560, %bb17 ]
  br label %bb1.i.i80

bb1.i.i80:                                        ; preds = %bb1.i.i80, %bb1.i.preheader.i77
  %_0.i1.i.i81 = load volatile i32, ptr inttoptr (i64 150994968 to ptr), align 8
  %_2.i.i82 = and i32 %_0.i1.i.i81, 32
  %377 = icmp eq i32 %_2.i.i82, 0
  br i1 %377, label %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i83, label %bb1.i.i80

_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i83:      ; preds = %bb1.i.i80
  %_0.i7.i84 = zext i8 %_0.i7.in.i78 to i32
  store volatile i32 %_0.i7.i84, ptr inttoptr (i64 150994944 to ptr), align 16777216
  %378 = add i32 %address.sroa.0.06.i79, 1
  %379 = zext i32 %378 to i64
  %_3.i.i85 = inttoptr i64 %379 to ptr
  %_0.i2.i86 = load volatile i8, ptr %_3.i.i85, align 1
  %380 = icmp eq i8 %_0.i2.i86, 0
  br i1 %380, label %bb6.outer.backedge, label %bb1.i.preheader.i77

bb20:                                             ; preds = %_RNvCs76KHTDODLsn_6kernel8get_byte.exit, %_RNvCs76KHTDODLsn_6kernel8get_byte.exit
  %381 = icmp eq i32 %len.sroa.0.0.ph, 0
  %or.cond1 = select i1 %overflow.sroa.0.0.off0.ph, i1 true, i1 %381
  br i1 %or.cond1, label %bb6.outer.backedge, label %bb22

bb25:                                             ; preds = %_RNvCs76KHTDODLsn_6kernel8get_byte.exit
  %_0.i.le245 = and i32 %_0.i3.i, 255
  %382 = add nsw i32 %_0.i.le245, -32
  %or.cond = icmp ult i32 %382, 95
  br i1 %or.cond, label %bb27, label %bb6.outer.backedge

bb22:                                             ; preds = %bb20
  %383 = add i32 %len.sroa.0.0.ph, -1
  %_0.i24.i89 = load volatile i8, ptr inttoptr (i64 65811 to ptr), align 1
  %384 = icmp eq i8 %_0.i24.i89, 0
  br i1 %384, label %bb6.outer.backedge, label %bb1.i.preheader.i90

bb6.outer.backedge:                               ; preds = %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i96, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i83, %bb22, %bb17, %bb27, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit, %bb25, %bb20
  %after_cr.sroa.0.0.off0.ph.be = phi i1 [ false, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit ], [ false, %bb27 ], [ false, %bb25 ], [ false, %bb20 ], [ %_10.le, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i83 ], [ %_10.le, %bb17 ], [ false, %bb22 ], [ false, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i96 ]
  %overflow.sroa.0.0.off0.ph.be = phi i1 [ false, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit ], [ true, %bb27 ], [ %overflow.sroa.0.0.off0.ph, %bb25 ], [ %overflow.sroa.0.0.off0.ph, %bb20 ], [ false, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i83 ], [ false, %bb17 ], [ false, %bb22 ], [ false, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i96 ]
  %len.sroa.0.0.ph.be = phi i32 [ %391, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit ], [ %len.sroa.0.0.ph, %bb27 ], [ %len.sroa.0.0.ph, %bb25 ], [ %len.sroa.0.0.ph, %bb20 ], [ 0, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i83 ], [ 0, %bb17 ], [ %383, %bb22 ], [ %383, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i96 ]
  br label %bb6.outer

bb1.i.preheader.i90:                              ; preds = %bb22, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i96
  %_0.i7.in.i91 = phi i8 [ %_0.i2.i99, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i96 ], [ %_0.i24.i89, %bb22 ]
  %address.sroa.0.06.i92 = phi i32 [ %386, %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i96 ], [ 65811, %bb22 ]
  br label %bb1.i.i93

bb1.i.i93:                                        ; preds = %bb1.i.i93, %bb1.i.preheader.i90
  %_0.i1.i.i94 = load volatile i32, ptr inttoptr (i64 150994968 to ptr), align 8
  %_2.i.i95 = and i32 %_0.i1.i.i94, 32
  %385 = icmp eq i32 %_2.i.i95, 0
  br i1 %385, label %_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i96, label %bb1.i.i93

_RNvCs76KHTDODLsn_6kernel8put_byte.exit.i96:      ; preds = %bb1.i.i93
  %_0.i7.i97 = zext i8 %_0.i7.in.i91 to i32
  store volatile i32 %_0.i7.i97, ptr inttoptr (i64 150994944 to ptr), align 16777216
  %386 = add i32 %address.sroa.0.06.i92, 1
  %387 = zext i32 %386 to i64
  %_3.i.i98 = inttoptr i64 %387 to ptr
  %_0.i2.i99 = load volatile i8, ptr %_3.i.i98, align 1
  %388 = icmp eq i8 %_0.i2.i99, 0
  br i1 %388, label %bb6.outer.backedge, label %bb1.i.preheader.i90

bb27:                                             ; preds = %bb25
  %_22 = icmp ugt i32 %len.sroa.0.0.ph, 119
  %or.cond2.not = select i1 %overflow.sroa.0.0.off0.ph, i1 true, i1 %_22
  br i1 %or.cond2.not, label %bb6.outer.backedge, label %bb29

bb29:                                             ; preds = %bb27
  %_25 = or disjoint i32 %len.sroa.0.0.ph, 1077940224
  %389 = zext nneg i32 %_25 to i64
  %_3.i = inttoptr i64 %389 to ptr
  store volatile i8 %trunc, ptr %_3.i, align 1
  br label %bb1.i102

bb1.i102:                                         ; preds = %bb1.i102, %bb29
  %_0.i1.i = load volatile i32, ptr inttoptr (i64 150994968 to ptr), align 8
  %_2.i103 = and i32 %_0.i1.i, 32
  %390 = icmp eq i32 %_2.i103, 0
  br i1 %390, label %_RNvCs76KHTDODLsn_6kernel8put_byte.exit, label %bb1.i102

_RNvCs76KHTDODLsn_6kernel8put_byte.exit:          ; preds = %bb1.i102
  %391 = add nuw nsw i32 %len.sroa.0.0.ph, 1
  store volatile i32 %_0.i.le245, ptr inttoptr (i64 150994944 to ptr), align 16777216
  br label %bb6.outer.backedge
}

; Function Attrs: mustprogress nocallback nofree nosync nounwind willreturn
declare void @llvm.aarch64.hint(i32) #4

; Function Attrs: nocallback nocreateundeforpoison nofree nosync nounwind speculatable willreturn memory(none)
declare i32 @llvm.usub.sat.i32(i32, i32) #5

; Function Attrs: nocallback nocreateundeforpoison nofree nosync nounwind speculatable willreturn memory(none)
declare i32 @llvm.umax.i32(i32, i32) #5

attributes #0 = { nofree norecurse noredzone nounwind optsize memory(readwrite, target_mem0: none, target_mem1: none) uwtable "probe-stack"="inline-asm" "target-cpu"="generic" "target-features"="+v8a,+strict-align,-aes,-dotprod,-f32mm,-f64mm,-complxnum,-fp16fml,-fullfp16,-jsconv,-neon,-fp-armv8,-rdm,-sha2,-sha3,-sm4,-sme-fa64,-sve,-sve2,-sve2-aes,-sve2-bitperm,-sve2-sha3,-sve2-sm4,-sve2p1,-v8.1a,-v8.2a,-v8.3a,-v8.4a,-v8.5a,-v8.6a,-v8.7a,-v8.8a,-v8.9a,-v9.1a,-v9.2a,-v9.3a,-v9.4a,-v9.5a,-v9a" }
attributes #1 = { nofree norecurse noredzone nounwind optsize uwtable "probe-stack"="inline-asm" "target-cpu"="generic" "target-features"="+v8a,+strict-align,-aes,-dotprod,-f32mm,-f64mm,-complxnum,-fp16fml,-fullfp16,-jsconv,-neon,-fp-armv8,-rdm,-sha2,-sha3,-sm4,-sme-fa64,-sve,-sve2,-sve2-aes,-sve2-bitperm,-sve2-sha3,-sve2-sm4,-sve2p1,-v8.1a,-v8.2a,-v8.3a,-v8.4a,-v8.5a,-v8.6a,-v8.7a,-v8.8a,-v8.9a,-v9.1a,-v9.2a,-v9.3a,-v9.4a,-v9.5a,-v9a" }
attributes #2 = { nofree noredzone nounwind optsize memory(readwrite, target_mem0: none, target_mem1: none) uwtable "probe-stack"="inline-asm" "target-cpu"="generic" "target-features"="+v8a,+strict-align,-aes,-dotprod,-f32mm,-f64mm,-complxnum,-fp16fml,-fullfp16,-jsconv,-neon,-fp-armv8,-rdm,-sha2,-sha3,-sm4,-sme-fa64,-sve,-sve2,-sve2-aes,-sve2-bitperm,-sve2-sha3,-sve2-sm4,-sve2p1,-v8.1a,-v8.2a,-v8.3a,-v8.4a,-v8.5a,-v8.6a,-v8.7a,-v8.8a,-v8.9a,-v9.1a,-v9.2a,-v9.3a,-v9.4a,-v9.5a,-v9a" }
attributes #3 = { nofree noredzone noreturn nounwind optsize uwtable "probe-stack"="inline-asm" "target-cpu"="generic" "target-features"="+v8a,+strict-align,-aes,-dotprod,-f32mm,-f64mm,-complxnum,-fp16fml,-fullfp16,-jsconv,-neon,-fp-armv8,-rdm,-sha2,-sha3,-sm4,-sme-fa64,-sve,-sve2,-sve2-aes,-sve2-bitperm,-sve2-sha3,-sve2-sm4,-sve2p1,-v8.1a,-v8.2a,-v8.3a,-v8.4a,-v8.5a,-v8.6a,-v8.7a,-v8.8a,-v8.9a,-v9.1a,-v9.2a,-v9.3a,-v9.4a,-v9.5a,-v9a" }
attributes #4 = { mustprogress nocallback nofree nosync nounwind willreturn }
attributes #5 = { nocallback nocreateundeforpoison nofree nosync nounwind speculatable willreturn memory(none) }
attributes #6 = { nounwind }

!llvm.module.flags = !{!0}
!llvm.ident = !{!1}

!0 = !{i32 7, !"uwtable", i32 2}
!1 = !{!"rustc version 1.99.0-nightly (87e5904f5 2026-07-20)"}
