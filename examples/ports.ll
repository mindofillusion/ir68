; ModuleID = 'ir68_input.fc767705bfba8012-cgu.0'
source_filename = "ir68_input.fc767705bfba8012-cgu.0"
target datalayout = "E-m:e-p:32:16:32-i8:8:8-i16:16:16-i32:16:32-n8:16:32-a:0:16-S16"
target triple = "m68k"

; Function Attrs: mustprogress nofree norecurse nosync nounwind willreturn memory(none)
define dso_local noundef zeroext i1 @congested_window(i16 noundef zeroext %mode) unnamed_addr #0 {
start:
  %_4 = lshr i16 %mode, 7
  %_3 = add nuw nsw i16 %_4, 264
  %_2 = and i16 %_3, 510
  %0 = add nsw i16 %_2, -198
  %_0.sroa.0.0 = icmp ult i16 %0, 22
  ret i1 %_0.sroa.0.0
}

; Function Attrs: mustprogress nofree norecurse nosync nounwind willreturn memory(none)
define dso_local noundef zeroext i16 @dial_art(i16 noundef zeroext %rest) unnamed_addr #0 {
start:
  %_2 = mul i16 %rest, 3
  %_0 = add i16 %_2, 1729
  ret i16 %_0
}

; Function Attrs: mustprogress nofree norecurse nosync nounwind willreturn memory(none)
define dso_local noundef zeroext i1 @dial_window(i16 noundef zeroext %mode) unnamed_addr #0 {
start:
  %_4 = lshr i16 %mode, 7
  %_3 = add nuw nsw i16 %_4, 264
  %_2 = and i16 %_3, 511
  %0 = add nsw i16 %_2, -236
  %_0.sroa.0.0 = icmp ult i16 %0, 13
  ret i1 %_0.sroa.0.0
}

; Function Attrs: mustprogress nofree norecurse nosync nounwind willreturn memory(none)
define dso_local noundef zeroext range(i16 1, -126) i16 @dial_y(i16 noundef zeroext %origin) unnamed_addr #0 {
start:
  %0 = shl i16 %origin, 7
  %_0 = sub i16 -3071, %0
  ret i16 %_0
}

; Function Attrs: mustprogress nofree norecurse nosync nounwind willreturn memory(none)
define dso_local noundef zeroext i1 @hold_window(i16 noundef zeroext %mode) unnamed_addr #0 {
start:
  %_4 = lshr i16 %mode, 7
  %_3 = add nuw nsw i16 %_4, 264
  %_2 = and i16 %_3, 510
  %0 = add nsw i16 %_2, -242
  %_0.sroa.0.0 = icmp ult i16 %0, 22
  ret i1 %_0.sroa.0.0
}

; Function Attrs: mustprogress nofree norecurse nosync nounwind willreturn memory(none)
define dso_local noundef zeroext i1 @list_window(i16 noundef zeroext %mode) unnamed_addr #0 {
start:
  %_4 = lshr i16 %mode, 7
  %_3 = add nuw nsw i16 %_4, 264
  %_2 = and i16 %_3, 510
  %0 = add nsw i16 %_2, -194
  %_0.sroa.0.0 = icmp ult i16 %0, 16
  ret i1 %_0.sroa.0.0
}

; Function Attrs: mustprogress nofree norecurse nosync nounwind willreturn memory(none)
define dso_local noundef zeroext i1 @reserve_window(i16 noundef zeroext %mode) unnamed_addr #0 {
start:
  %_4 = lshr i16 %mode, 7
  %_3 = add nuw nsw i16 %_4, 264
  %_2 = and i16 %_3, 510
  %0 = add nsw i16 %_2, -194
  %_0.sroa.0.0 = icmp ult i16 %0, 4
  ret i1 %_0.sroa.0.0
}

; Function Attrs: nounwind
define dso_local void @visible(ptr noalias nofree noundef readonly align 2 captures(none) dereferenceable(216) %cars, i16 noundef zeroext %origin, i16 noundef zeroext %reach, ptr nofree noundef nonnull readonly captures(none) %0) unnamed_addr #1 {
start:
  br label %bb7.i

bb7.i:                                            ; preds = %start, %bb4.i
  %iter.sroa.0.0.idx.i1 = phi i32 [ 0, %start ], [ %iter.sroa.0.0.add.i, %bb4.i ]
  %iter.sroa.0.0.ptr.i2 = getelementptr inbounds nuw i8, ptr %cars, i32 %iter.sroa.0.0.idx.i1
  %iter.sroa.0.0.add.i = add nuw nsw i32 %iter.sroa.0.0.idx.i1, 12
  %1 = getelementptr inbounds nuw i8, ptr %iter.sroa.0.0.ptr.i2, i32 2
  %_9.i = load i16, ptr %1, align 2, !alias.scope !1, !noalias !4, !noundef !6
  %delta.i = sub i16 %_9.i, %origin
  %_10.i = icmp ugt i16 %reach, %delta.i
  br i1 %_10.i, label %bb2.i, label %bb4.i

bb4.i:                                            ; preds = %bb2.i, %bb7.i
  %_26.i = icmp eq i32 %iter.sroa.0.0.add.i, 216
  br i1 %_26.i, label %_RINvCslFQU8w8yCxa_10ir68_input7projectKj12_NCNvB2_7visible0EB2_.exit, label %bb7.i

bb2.i:                                            ; preds = %bb7.i
  %2 = getelementptr inbounds nuw i8, ptr %iter.sroa.0.0.ptr.i2, i32 4
  %_14.i = load i16, ptr %2, align 2, !alias.scope !1, !noalias !4, !noundef !6
  tail call void %0(i16 noundef zeroext %delta.i, i16 noundef signext %_14.i, i16 noundef zeroext 53) #2, !inline_history !7
  br label %bb4.i

_RINvCslFQU8w8yCxa_10ir68_input7projectKj12_NCNvB2_7visible0EB2_.exit: ; preds = %bb4.i
  ret void
}

attributes #0 = { mustprogress nofree norecurse nosync nounwind willreturn memory(none) "target-cpu"="M68000" }
attributes #1 = { nounwind "target-cpu"="M68000" }
attributes #2 = { nounwind }

!llvm.ident = !{!0}

!0 = !{!"rustc version 1.103.0-nightly (f80689d74 2026-12-18)"}
!1 = !{!2}
!2 = distinct !{!2, !3, !"_RINvCslFQU8w8yCxa_10ir68_input7projectKj12_NCNvB2_7visible0EB2_: %cars"}
!3 = distinct !{!3, !"_RINvCslFQU8w8yCxa_10ir68_input7projectKj12_NCNvB2_7visible0EB2_"}
!4 = !{!5}
!5 = distinct !{!5, !3, !"_RINvCslFQU8w8yCxa_10ir68_input7projectKj12_NCNvB2_7visible0EB2_: argument 1"}
!6 = !{}
!7 = distinct !{null}
