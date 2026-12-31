// Exécuter le pilote assemblé avec le coeur Z80 de Geolith.
// Le YM2610 est simulé au niveau des ports, sans délai BUSY ni rendu audio.
#include "z80.h"
#include <assert.h>
#include <string.h>

static z80 cpu;
static uint8_t mem[65536], latch, reply, reg[2], tag;
static unsigned peak, steps, released, drums, selected, ticks;
enum { PLAY=0xf801, PAGE, POS, REM, SPEED, VOL, MASK, FX,
       STATE=0xf812, EVENT, INSERT };
static uint8_t read8(void *u, uint16_t a) { (void)u; return mem[a]; }
static void write8(void *u, uint16_t a, uint8_t v) {
    (void)u; assert(a>=0xf800); mem[a]=v;
}
static uint8_t in(z80 *z, uint16_t p) {
    (void)z; return (p&255)==0 ? latch : 0;
}
static void out(z80 *z,uint16_t p,uint8_t v) {
    (void)z;
    switch(p&255) {
    case 0: latch=v; break;
    case 12: reply=v; break;
    case 4: reg[0]=v; break;
    case 6: reg[1]=v; break;
    case 5:
        if(reg[0]==0x28 && v==5) released++;
        if(reg[0]==8) selected=v;
        break;
    case 7: if(reg[1]==0 && v==1) drums++; break;
    }
}
static unsigned run(void) {
    unsigned cycles=0;
    do { cycles+=z80_step(&cpu); assert(cycles<100000); }
    while(!cpu.halted || cpu.irq_pending || cpu.nmi_pending);
    return cycles;
}
static void tick(uint8_t cmd) {
    uint8_t token=0;
    if(cmd) {
        tag^=128;
        token=latch=cmd|tag;
        z80_pulse_nmi(&cpu);
        run();
        assert(latch==0);
    }
    z80_pulse_irq(&cpu,0xff);
    unsigned cycles=run();
    if(cycles>peak) peak=cycles;
    if(cmd) assert(reply==token);
    ticks++;
}
static void next(int page,int step,int mask) {
    while(mem[REM]) tick(0);
    tick(0);
    if(!mem[PLAY] || mem[PAGE]!=page || mem[POS]!=8*step || mem[MASK]!=mask) {
        fprintf(stderr,"tick %u expected %d:%d/%d got %d:%d/%d play=%d\n",
            ticks,page,step,mask,mem[PAGE],mem[POS]/8,mem[MASK],mem[PLAY]);
        assert(0);
    }
    steps++;
}
static void start(void) {
    tick(16);
    assert(mem[PLAY] && !mem[PAGE] && mem[POS]==8 && mem[REM]==7);
    assert(!mem[EVENT] && !mem[INSERT]);
}
// Repérer les pages effectivement jouées, après la décision du Z80.
// Vérifier aussi les 31 pas intermédiaires et la durée de chaque pas.
static unsigned trace_page(unsigned expected_base) {
    unsigned page=mem[PAGE], at=ticks;
    assert(mem[PLAY] && mem[POS]==8 && page>=expected_base && page<expected_base+13);
    for(unsigned step=0;step<32;step++) {
        unsigned duration=mem[REM]+1;
        assert(expected_base==0 ? (duration==13 || duration==14) : (duration==12 || duration==13));
        while(mem[REM]) tick(0);
        tick(0);
        if(step<31) {
            // Le dernier pas précharge déjà le numéro de la page suivante.
            assert(mem[PLAY] && mem[PAGE]==page+(step==30) && mem[POS]==(step+2)*8%256);
        }
    }
    printf("%u,%u,%u\n",at,page,ticks-at);
    return page;
}
static void routes(void) {
    tick(76); // vitesse de base 12
    tick(16);
    assert(mem[PAGE]==0);
    puts("tick,page,duration");
    unsigned visits[25]={0};
    for(int song=0;song<2;song++) {
        uint8_t seen[512][9];
        int period=0;
        for(int i=0;i<512;i++) {
            // Le contexte, les sorties et les curseurs suffisent à décrire
            // la suite des pages quand le jeu ne donne plus de consigne.
            assert(!mem[INSERT] && !mem[0xf819] && !mem[EVENT] && mem[STATE]==4);
            seen[i][0]=mem[PAGE];
            memcpy(seen[i]+1,mem+0xf820,8);
            for(int j=0;!period && j<i;j++) {
                if(!memcmp(seen[i],seen[j],9)) {
                    period=i-j;
                    fprintf(stderr,"Song %d repeat after %d pages, period %d pages\n",song,i,period);
                }
            }
            int page=(int)trace_page(song*12);
            assert((i==0)==(page==song*12));
            assert(page<song*12+11);
            visits[page]++;
        }
        assert(period>11);
        if(!song) {
            tick(30); // changement de morceau au prochain repère autorisé
            unsigned bridge_steps=0;
            for(int i=0;i<160 && mem[PAGE]!=12;i++) {
                while(mem[REM]) tick(0);
                tick(0);
                if(mem[0xf819]) bridge_steps++;
            }
            assert(bridge_steps==8);
            assert(mem[PLAY] && mem[PAGE]==12 && mem[POS]==8 && !mem[EVENT]);
        }
    }
    for(int i=1;i<=10;i++) assert(visits[i]>1 && visits[12+i]>1);
    tick(29);
    for(int i=0;i<220 && mem[PLAY];i++) {
        while(mem[REM]) tick(0);
        tick(0);
    }
    assert(!mem[PLAY] && mem[PAGE]==24);
    tick(16); assert(mem[PAGE]==0 && !mem[EVENT]);
    for(int i=0;i<8;i++) assert(!mem[0xf820+i]);
    tick(29);
    for(int i=0;i<180 && mem[PLAY];i++) {
        while(mem[REM]) tick(0);
        tick(0);
    }
    assert(!mem[PLAY] && mem[PAGE]==11);
    // Vérifier les 22 sorties en demandant la liaison dès le premier pas
    // de la page précédente, y compris le pont de 40 croches du second titre.
    for(int song=0;song<2;song++) for(int p=0;p<11;p++) {
        tick(96+song*12+p); // page absolue
        assert(mem[POS]==8);
        tick(30);
        for(int i=0;i<32;i++) {
            while(mem[REM]) tick(0);
            tick(0);
        }
        assert(mem[0xf819] && !mem[EVENT] && mem[PAGE]==11+song*12);
        for(int i=0;i<(song?40:8);i++) {
            while(mem[REM]) tick(0);
            tick(0);
        }
        assert(!mem[0xf819] && mem[PLAY] && mem[PAGE]==(song?0:12) && mem[POS]==8);
    }
    fprintf(stderr,"OK 1024 pages, %u IRQ, peak %u Z80 cycles (no YM busy)\n",ticks,peak);
}
int main(int argc,char **argv) {
    assert(argc==2 || argc==3);
    FILE *f=fopen(argv[1],"rb"); assert(f);
    assert(fread(mem,1,32769,f)<=32768); fclose(f);
    z80_init(&cpu);
    cpu.read_byte=read8; cpu.write_byte=write8;
    cpu.port_in=in; cpu.port_out=out;
    run();
    if(argc==3) { routes(); return 0; }
    start();
    assert(selected==11 && drums==1);
    // Pause entre deux pas, événement acquitté mais sans départ anticipé.
    tick(29); assert(mem[EVENT] && !mem[INSERT]);
    tick(18); unsigned remaining=mem[REM];
    tick(18); tick(0); assert(!mem[PLAY] && mem[REM]==remaining);
    tick(19); assert(mem[PLAY] && mem[REM]==remaining-1);
    next(0,2,15); next(0,3,15); next(0,4,15);
    next(2,1,9); assert(mem[INSERT] && !mem[EVENT] && selected==11);
    // Une nouvelle ambiance et une autre demande arrivent pendant l'annonce.
    tick(27); tick(30); tick(32); assert(mem[FX]);
    next(2,2,9); next(2,3,9);
    next(1,9,15); assert(!mem[INSERT] && mem[EVENT]);
    next(1,10,15); next(3,1,15); assert(!mem[EVENT]);
    next(3,2,15);
    while(mem[REM]) tick(0);
    tick(0); assert(!mem[PLAY] && !selected);
    tick(19); assert(!mem[PLAY]);
    // Annulation, état stable et reprise sans redéclencher le début de page.
    start(); tick(29); tick(64); tick(26);
    for(int i=2;i<=4;i++) next(0,i,15);
    next(0,5,3);
    for(int i=6;i<=9;i++) next(0,i,3);
    tick(25);
    for(int i=10;i<32;i++) next(0,i,3);
    next(0,0,3); next(0,1,3);
    for(int i=2;i<=4;i++) next(0,i,3);
    next(0,5,15);
    // Nouveau déclencheur remplace l'ancien et attend un repère compatible.
    start(); tick(29); tick(31);
    for(int i=2;i<=31;i++) next(0,i,15);
    assert(mem[EVENT]); next(1,0,15); assert(!mem[EVENT]);
    // Un arrêt dans l'insert rétablit le masque, sans réveil sur Resume.
    start(); tick(29);
    for(int i=2;i<=4;i++) next(0,i,15);
    next(2,1,9); tick(20);
    assert(!mem[INSERT] && !mem[PLAY] && mem[MASK]==15);
    tick(19); assert(!mem[PLAY]);
    // Retour au même pas si le contexte n'a pas changé.
    start(); tick(29);
    for(int i=2;i<=4;i++) next(0,i,15);
    next(2,1,9); next(2,2,9); next(2,3,9); next(0,5,15);
    next(0,6,15); assert(!mem[EVENT] && !mem[INSERT] && released);
    start(); tick(28);
    unsigned keys_before=released;
    next(1,2,15);
    assert(selected==11 && released==keys_before);
    next(1,3,15);
    assert(!selected && released>keys_before);
    printf("OK %u IRQ, %u step checks, peak %u Z80 cycles (no YM busy)\n",ticks,steps,peak);
}
