/* Banc sans ROM commerciale. Compiler avec le coeur Z80 de Geolith et son z80.h.
 * Les ports du YM simulent un circuit disponible. Aucun contrôle de cadence ici. */
#include "z80.h"
#include <assert.h>
#include <stdio.h>
#include <string.h>
static z80 z;
static uint8_t mem[65536], latch, reg, sorties[64];
static unsigned n;
static uint8_t lire(void *u,uint16_t a){return mem[a];}
static void ecrire(void *u,uint16_t a,uint8_t v){
    assert(a>=0xf800);
    if(a>=0xfa00 && a<0xfb00) assert(a<0xfa20);
    mem[a]=v;
}
static uint8_t entree(z80 *u,uint16_t p){return (p&255)?0:latch;}
static void sortie(z80 *u,uint16_t p,uint8_t v){
    if((p&255)==0)latch=0;
    if((p&255)==6)reg=v;
    if((p&255)==7 && reg>=0x10 && reg<=0x15){
        assert(n<sizeof sorties);
        sorties[n++]=v; /* bloc de début ADPCM-A, identifié par la table fictive */
    }
}
static void repos(void){
    for(int k=0;k<50000;k++){
        z80_step(&z);
        if(z.halted && !z.nmi_pending && !z.irq_pending)return;
    }
    assert(0);
}
static void envoyer(uint8_t v){
    latch=v; z80_pulse_nmi(&z); repos(); assert(latch==0);
}
static void vider(void){
    n=0;z80_pulse_irq(&z,0);repos();
    assert(mem[0xf814]==mem[0xf815]);
}
int main(int argc,char **argv){
    assert(argc==2);
    FILE *f=fopen(argv[1],"rb"); assert(f);
    size_t s=fread(mem,1,0x701,f);fclose(f);assert(s && s<=0x700);
    for(unsigned i=0;i<29;i++)mem[0x740+4*i]=i+1;
    z80_init(&z);
    z.read_byte=lire; z.write_byte=ecrire; z.port_in=entree; z.port_out=sortie;
    z80_reset(&z); repos();
    for(unsigned i=0;i<32;i++){
        unsigned debut=mem[0xf814];
        for(unsigned j=0;j<31;j++)envoyer(32+j%29);
        assert(mem[0xf814]==((debut+31)&31));
        assert(mem[0xf815]==debut);
        envoyer(60); /* pleine, refus de la nouvelle entrée */
        vider(); assert(n==31);
        for(unsigned j=0;j<n;j++)assert(sorties[j]==1+j%29);
        vider(); assert(!n);
    }
    for(unsigned i=0;i<22;i++)envoyer(32+i);
    envoyer(15);vider();assert(!n);
    envoyer(60);vider();assert(n==1 && sorties[0]==29);
    puts("32 origines, FIFO 31/32, ordre, limite, arrêt et reprise OK");
}
