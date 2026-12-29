"""Génération MC68000 des segments opaques à 4 plans pour l'interface en registres."""
def kernel(color,offsets):
    if not 0<=color<16 or len(offsets)!=7 or offsets[0]!=0:raise ValueError()
    asm=[]
    def emit(*ops):asm.extend('    '+s for s in ops)
    def mark(s):asm.append(s+':')
    def edge(size='w'):
        if color!=15:emit('move.'+size+' d6,d1','not.'+size+' d1')
        stores(size,None)
    def stores(size,zero):
        for plane in range(4):
            one=color&(1<<plane)
            addr=f"{plane*8000-(2 if size=='w' else 4)}(a3)" if plane else '(a3)+'
            op,reg=(('or','d6') if one else ('and','d1'))if zero is None else ('move','d1' if one else zero)
            emit(f"{op}.{size} {reg},{addr}")
    mark('start')
    for k in range(6):
        # A3 pointe sur la ligne. D4 est x, D5 vaut le double de la longueur.
        mark(f'case{k}')
        emit('moveq #-16,d6','and.w d4,d6','lsr.w #3,d6','adda.w d6,a3',
             'moveq #15,d6','and.w d4,d6','add.w d6,d6')
        if k:emit('add.w d6,d5')
        if k==0:
            emit('move.w -32(a1,d6.w),d6')
            edge()
        elif k==1:
            emit('cmpi.w #34,d5','bpl.s join1','lsl.w #4,d5','add.w d6,d5','move.w 32(a1,d5.w),d6')
            edge()
            emit('rts')
            mark('join1')
            emit('move.w 32(a1,d6.w),d6','swap d6','move.w -32(a1,d5.w),d6')
            edge('l')
        elif k<5:
            emit(f'cmpi.w #{32*k+2},d5',f'bmi.s join{k-1}')
            mark(f'join{k}')
            emit('move.w 32(a1,d6.w),d6')
            edge()
            emit(f'move.w {-32*k}(a1,d5.w),d6')
            if color!=15:emit('moveq #0,d7')
            if color:emit('moveq #-1,d1')
            if k>=3:stores('l','d7')
            if k!=3:stores('w','d7')
            edge()
        else:
            emit('move.w 32(a1,d6.w),d6')
            edge()
            if color!=15:emit('moveq #0,d6')
            if color:emit('moveq #-1,d1')
            stores('w','d6')
            emit('moveq #64,d7','subi.w #128,d5')
            mark('wide')
            stores('l','d6')
            emit('sub.w d7,d5','bpl.s wide','addi.w #32,d5','bpl.s tail','addi.w #32,d5','move.w (a1,d5.w),d6')
            edge()
            emit('rts')
            mark('tail')
            stores('w','d6')
            emit('move.w (a1,d5.w),d6')
            edge()
        emit('rts',f'dcb.b {offsets[k+1]}-(*-start),0')
    return '\n'.join(asm)+'\n'

