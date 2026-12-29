    dcb.b $8c0-*,0
bound3d:
    move.l 4(sp),d0
    cmp.l 8(sp),d0
    bge.s .max
    move.l 8(sp),d0
.max:
    cmp.l 12(sp),d0
    ble.s .done
    move.l 12(sp),d0
.done:
    rts
