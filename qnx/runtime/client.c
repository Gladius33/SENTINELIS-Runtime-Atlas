/* Authorized QNX lab client; no automatic reconnect or retries. */
#include "aegis_runtime.h"
#include <sys/neutrino.h>
#include <time.h>
#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <inttypes.h>
#include <limits.h>
#include <unistd.h>
#include <secpol/secpol.h>
static int number(const char *s,uint64_t *v){
 if(!s||!*s)return -1;
 for(const char *p=s;*p;p++)if(*p<'0'||*p>'9')return -1;
 errno=0;char *end=NULL;unsigned long long x=strtoull(s,&end,10);if(errno||*end)return -1;
 *v=x;return 0;
}
int main(int argc,char **argv){
 if(argc!=8&&argc!=9){fprintf(stderr,"usage: %s PID CHID EXPECTED_TYPE EPOCH observe|command|probe|status SEQ AMOUNT [EXPECTED_CALLER_TYPE]\n",argv[0]);return 2;}
 uint64_t pid,chid,type,epoch,seq,amount;
 if(number(argv[1],&pid)||number(argv[2],&chid)||number(argv[3],&type)||number(argv[4],&epoch)||number(argv[6],&seq)||number(argv[7],&amount)||!pid||pid>INT_MAX||chid>INT_MAX||!type||type>UINT32_MAX)return 2;
 if(argc==9){uint64_t caller;if(number(argv[8],&caller)||!caller||caller>UINT32_MAX||geteuid()==0||getegid()==0||secpol_type_id()!=caller){fprintf(stderr,"caller type or non-root launch mismatch\n");return 2;}}
 int probe=strcmp(argv[5],"probe")==0;
 aegis_request q={0};q.epoch=epoch;q.sequence=seq;q.amount=amount;
 if(!probe){if(!strcmp(argv[5],"observe"))q.op=AEGIS_OBSERVE;else if(!strcmp(argv[5],"command"))q.op=AEGIS_COMMAND;else if(!strcmp(argv[5],"status")&&seq==0&&amount==0)q.op=AEGIS_STATUS;else return 2;}
 int coid=ConnectAttach(0,(pid_t)pid,(int)chid,_NTO_SIDE_CHANNEL,_NTO_COF_CLOEXEC);
 if(coid<0){int e=errno;printf("CONNECT_DENIED errno=%d\n",e);return (e==EACCES||e==EPERM)?3:7;}
 struct _server_info i;
 if(ConnectServerInfo(0,coid,&i)!=coid||i.pid!=(pid_t)pid||i.chid!=(int)chid||(i.flags&_NTO_COF_DEAD)||i.type_id!=type){ConnectDetach(coid);fprintf(stderr,"server identity mismatch\n");return 4;}
 if(probe){ConnectDetach(coid);puts("CONNECT_ALLOWED");return 0;}
 struct timespec begin={0},end={0};if(clock_gettime(CLOCK_MONOTONIC,&begin)<0){ConnectDetach(coid);return 5;}
 uint64_t ns=UINT64_C(2000000000);aegis_reply r={0};
 if(TimerTimeout(CLOCK_MONOTONIC,_NTO_TIMEOUT_SEND|_NTO_TIMEOUT_REPLY,NULL,&ns,NULL)<0){ConnectDetach(coid);return 5;}
 long rc=MsgSend(coid,&q,sizeof(q),&r,sizeof(r));int e=errno;int measured=clock_gettime(CLOCK_MONOTONIC,&end)==0;ConnectDetach(coid);
 if(rc!=0){printf("IPC_UNCERTAIN errno=%d\n",e);return 5;}
 if(argc==9&&measured&&end.tv_sec>=begin.tv_sec&&end.tv_sec-begin.tv_sec<60){int64_t elapsed=(int64_t)(end.tv_sec-begin.tv_sec)*INT64_C(1000000000)+(end.tv_nsec-begin.tv_nsec);if(elapsed>=0)printf("AEGIS_IPC_NS %" PRIi64 "\n",elapsed);}
 if(q.op==AEGIS_STATUS&&r.code==AEGIS_OK){
  printf("AEGIS_STATUS_V1 epoch=%" PRIu64 " locked=%" PRIu64 " obs_seq=%" PRIu64 " context=%" PRIu64 " reserved=%" PRIu64 " confirmed=%" PRIu64 " sample_ms=%" PRIu64 " code=%" PRIu64 "\n",r.epoch,r.subject,r.token,r.revision,r.amount,r.total,r.deadline,r.code);
  return 0;
 }
 printf("REPLY code=%" PRIu64 " epoch=%" PRIu64 " token=%" PRIu64 " subject=%" PRIu64 " amount=%" PRIu64 " total=%" PRIu64 "\n",r.code,r.epoch,r.token,r.subject,r.amount,r.total);
 return r.code==AEGIS_OK?0:6;
}
