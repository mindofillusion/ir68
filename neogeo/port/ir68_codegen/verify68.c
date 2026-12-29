/* Backend de vérification IR68. CPU seul, ROM immuable, écritures bornées.
   Les positions de départ et de retour sont choisies par le client. */
#include "m68k.h"
#include <stdint.h>
#include <stddef.h>
#include <setjmp.h>
static uint8_t *m;
static jmp_buf quit;
static unsigned stop,low,high,stk,status,elapsed,deepest;
static void leave(unsigned e) {
    status=e;
    elapsed=m68k_cycles_run();
    longjmp(quit,1);
}
unsigned m68k_read_memory_8(unsigned a){
    if(a>=0x110000)leave(2);
    return m[a];
}
unsigned m68k_read_memory_16(unsigned a){
    if(a&1)leave(3);
    return (m68k_read_memory_8(a)<<8)|m68k_read_memory_8(a+1);
}
unsigned m68k_read_memory_32(unsigned a){
    return (m68k_read_memory_16(a)<<16)|m68k_read_memory_16(a+2);
}
void m68k_write_memory_8(unsigned a,unsigned v){
    if(a<0x100000 || a>=0x110000 || !((low<=a && a<high) || (stk<=a && a<0x10ff00)))leave(4);
    m[a]=v;
}
/* Le journal est inactif hors du test de transfert SCB. */
static uint32_t *scb_log;
static unsigned scb_len, scb_max;
unsigned ir68_trace(uint32_t *buf, unsigned capacity){
    unsigned count=scb_len;
    scb_log=buf; scb_len=0; scb_max=capacity;
    return count;
}
void m68k_write_memory_16(unsigned a,unsigned v){
    if(scb_log && (a==0x3c0000 || a==0x3c0002)){
        if(scb_len>=scb_max)leave(9);
        scb_log[scb_len++]=((a&2)<<15)|(v&65535);
        return;
    }
    if(a&1)leave(5);
    m68k_write_memory_8(a,v>>8);
    m68k_write_memory_8(a+1,v);
}
void m68k_write_memory_32(unsigned a,unsigned v){
    if(scb_log && a>=0x3c0000)leave(10);
    m68k_write_memory_16(a,v>>16);
    m68k_write_memory_16(a+2,v);
}
int geo_m68k_int_ack(int level){leave(6);return 0;}
static void hook(unsigned pc) {
    unsigned sp=m68k_get_reg(NULL,M68K_REG_A7);
    if(sp<deepest)deepest=sp;
    if(pc==stop)leave(0);
    if(pc>=0x100000 || pc<0x100 || sp<stk || sp>0x10ff00)leave(7);
}
/* regs D0..A7 en entrée et sortie, puis cycles et plus basse adresse de pile. */
unsigned ir68_run(uint8_t *memory,unsigned *regs,unsigned entry,unsigned until,
                  unsigned start,unsigned end,unsigned stack_min,int limit){
    m=memory;stop=until;low=start;high=end;stk=stack_min;deepest=0x10ff00;
    if(!setjmp(quit)){
        m68k_init();
        m68k_set_cpu_type(M68K_CPU_TYPE_68000);
        m68k_set_instr_hook_callback(NULL);
        m68k_pulse_reset();
        m68k_execute(1);
        m68k_set_irq(0);
        m68k_set_reg(M68K_REG_SR,0x2700);
        for(unsigned i=0;i<16;i++)m68k_set_reg(M68K_REG_D0+i,regs[i]);
        m68k_set_reg(M68K_REG_PC,entry);
        m68k_set_instr_hook_callback(hook);
        m68k_execute(limit);
        return 8;
    }
    for(unsigned i=0;i<16;i++)regs[i]=m68k_get_reg(NULL,M68K_REG_D0+i);
    regs[16]=elapsed;regs[17]=deepest;
    return status;
}
