/* Native C adapter compiled with synthetic QNX declarations and mock IPC on Linux. */
#include <time.h>
#include <assert.h>
#include <sys/wait.h>
static int fake_clock_gettime(clockid_t,struct timespec *);
#define clock_gettime fake_clock_gettime
#define main unused_server_entry
#include "../qnx/runtime/server.c"
#undef main
#undef clock_gettime
uint32_t secpol_type_id(void){return 14;}
static uint64_t fake_ms=100;
static int lose_ack;
static int peer_dead;
static int timeout_armed;
static aegis_state actuator;
static int fake_clock_gettime(clockid_t c,struct timespec *t){
 assert(c==CLOCK_MONOTONIC);t->tv_sec=(time_t)(fake_ms/1000);t->tv_nsec=(long)((fake_ms%1000)*1000000);return 0;
}
int ConnectAttach(unsigned n,pid_t p,int ch,unsigned x,int flags){(void)n;(void)p;(void)ch;(void)x;(void)flags;return 19;}
int ConnectServerInfo(pid_t p,int c,struct _server_info *i){(void)p;i->pid=42;i->chid=7;i->type_id=15;i->flags=peer_dead?_NTO_COF_DEAD:0;return c;}
int ConnectDetach(int c){(void)c;return 0;}
int TimerTimeout(clockid_t c,int flags,const struct sigevent *e,const uint64_t *ns,uint64_t *old){
 (void)e;(void)old;assert(c==CLOCK_MONOTONIC&&flags==(_NTO_TIMEOUT_SEND|_NTO_TIMEOUT_REPLY)&&*ns>0);timeout_armed=1;return 0;
}
long MsgSend(int c,const void *q,size_t n,void *reply,size_t r){
 assert(c==19&&n==sizeof(aegis_request)&&r==sizeof(aegis_reply)&&timeout_armed);timeout_armed=0;
 const aegis_request *req=q;assert(req->op==AEGIS_APPLY);
 aegis_reply a=aegis_apply(&actuator,14,req->grant,fake_ms+1);
 if(lose_ack){errno=ETIMEDOUT;return -1;}memcpy(reply,&a,sizeof(a));return 0;
}
int MsgReceive(int c,void *p,size_t n,struct _msg_info *i){(void)c;(void)p;(void)n;(void)i;return -1;}
int MsgReply(int c,long s,const void *p,size_t n){(void)c;(void)s;(void)p;(void)n;return 0;}
int MsgError(int c,int e){(void)c;(void)e;return 0;}
int ChannelCreate(unsigned f){(void)f;return 7;}
int ChannelDestroy(int c){(void)c;return 0;}
int main(int argc,char **argv){
 assert(argc==5);uint8_t b[104],k[32],sig[64];aegis_state guard={0};
 assert(read_exact(argv[1],b,sizeof(b))==0&&read_exact(argv[2],k,sizeof(k))==0&&read_exact(argv[3],sig,sizeof(sig))==0);
 assert(aegis_init(&guard,&b,&k,&sig)==AEGIS_OK&&aegis_init(&actuator,&b,&k,&sig)==AEGIS_OK);
 int role_lock=lock_role(argv[4],"guard");assert(role_lock>=0);
 pid_t child=fork();assert(child>=0);if(child==0){int other=lock_role(argv[4],"guard");_exit(other<0?0:1);}int child_status=0;assert(waitpid(child,&child_status,0)==child&&WIFEXITED(child_status)&&WEXITSTATUS(child_status)==0);
 assert(claim_epoch(argv[4],"guard",7)==0);assert(claim_epoch(argv[4],"guard",7)<0);
 assert(claim_epoch(argv[4],"guard",6)<0);
 assert(claim_epoch(argv[4],"guard",8)==0);
 assert(claim_epoch(argv[4],"guard",7)<0);
 assert(claim_epoch(argv[4],"actuator",7)==0);close(role_lock);
 assert(connect_peer(42,7,15)==19);assert(connect_peer(42,7,99)<0);peer_dead=1;assert(connect_peer(42,7,15)<0);peer_dead=0;
 assert(aegis_observe(&guard,13,7,1,1,fake_ms).code==AEGIS_OK);
 aegis_request q={0};q.op=AEGIS_COMMAND;q.epoch=7;q.sequence=1;q.amount=10;
 aegis_reply r=mediate(&guard,19,11,&q,fake_ms);assert(r.code==AEGIS_OK&&r.total==10);
 fake_ms+=2;lose_ack=1;q.sequence=2;
 r=mediate(&guard,19,11,&q,fake_ms);
 assert(r.code==AEGIS_UNCERTAIN&&guard.locked==1&&guard.spent[0]==10&&guard.reserved[0]==10&&actuator.spent[0]==20);
 fake_ms+=2;q.sequence=3;
 assert(mediate(&guard,19,11,&q,fake_ms).code==AEGIS_LOCKED);
 assert(actuator.spent[0]==20&&aegis_invariant(&guard)&&aegis_invariant(&actuator));
 aegis_state previous=guard;
 aegis_reply status=status_reply(&guard,1,13,7,fake_ms);
 assert(status.code==AEGIS_OK&&status.subject==1&&status.amount==10&&status.total==10);
 assert(status_reply(&guard,1,11,7,fake_ms).code==AEGIS_AUTH);
 assert(status_reply(&guard,1,13,8,fake_ms).code==2);
 assert(memcmp(&previous,&guard,sizeof(guard))==0);
 status=status_reply(&actuator,0,14,7,fake_ms+1);assert(status.code==AEGIS_OK&&status.total==20);
 assert(status_reply(&actuator,0,13,7,fake_ms+1).code==AEGIS_AUTH);
 puts("Synthetic IPC adapter: peer type, epoch marker and lost ACK after effect PASS");return 0;
}
