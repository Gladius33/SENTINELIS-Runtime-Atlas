#include "aegis_runtime.h"
#include <stdio.h>
#include <stdlib.h>
#include <assert.h>
static void read_exact(const char *path,void *buf,size_t n){
 FILE *f=fopen(path,"rb");assert(f);assert(fread(buf,1,n,f)==n);assert(fgetc(f)==EOF);assert(fclose(f)==0);
}
int main(int argc,char **argv){
 assert(argc==4);
 uint8_t bytes[104],key[32],sig[64];read_exact(argv[1],bytes,104);read_exact(argv[2],key,32);read_exact(argv[3],sig,64);
 aegis_state g={0},a={0};
 assert(aegis_state_size()==sizeof(g));assert(aegis_state_align()==_Alignof(aegis_state));
 assert(aegis_init(&g,&bytes,&key,&sig)==AEGIS_OK);assert(aegis_init(&a,&bytes,&key,&sig)==AEGIS_OK);
 assert(aegis_observe(&g,13,7,1,1,100).code==AEGIS_OK);
 uint64_t seq[2]={0};
 for(int i=0;i<12;i++){
  int s=i%2; aegis_reply r=aegis_reserve(&g,11+s,7,++seq[s],10,100);
  if(i<10){assert(r.code==AEGIS_OK);r=aegis_dispatch(&g,r.token,100);assert(r.code==AEGIS_OK);aegis_reply ack=aegis_apply(&a,14,r,101);assert(ack.code==AEGIS_OK);assert(aegis_settle(&g,r.token,1,ack).code==AEGIS_OK);}
  else assert(r.code==6);
  assert(aegis_invariant(&g)&&aegis_invariant(&a));
 }
 assert(g.spent[0]+g.spent[1]==100&&a.spent[0]+a.spent[1]==100);
 bytes[8]^=1;assert(aegis_init(&g,&bytes,&key,&sig)==AEGIS_INVALID);assert(g.locked==1);
 puts("C ABI: signed policy verified, 10 accepted / 2 denied, tampered policy rejected");
 return 0;
}
