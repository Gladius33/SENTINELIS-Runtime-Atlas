/* Native QNX IPC adapter. Lab simulator only; no physical device access. */
#include "aegis_runtime.h"
#include <sys/neutrino.h>
#include <sys/stat.h>
#include <sys/types.h>
#include <fcntl.h>
#include <unistd.h>
#include <time.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <errno.h>
#include <inttypes.h>
#include <limits.h>
#include <dirent.h>
#include <secpol/secpol.h>

static int read_exact(const char *path,void *buf,size_t n){
 FILE *f=fopen(path,"rb");if(!f)return -1;
 size_t got=fread(buf,1,n,f);int extra=fgetc(f);int bad=ferror(f);fclose(f);
 return got==n&&extra==EOF&&!bad?0:-1;
}
static int num(const char *s,uint64_t *v){
 if(!s||!*s)return -1;
 for(const char *p=s;*p;p++)if(*p<'0'||*p>'9')return -1;
 errno=0;char *end=NULL;unsigned long long x=strtoull(s,&end,10);
 if(errno||!end||*end)return -1;
 *v=(uint64_t)x;return 0;
}
static int monotonic(uint64_t *ms){
 struct timespec t;if(clock_gettime(CLOCK_MONOTONIC,&t)<0||t.tv_sec<0)return -1;
 if((uint64_t)t.tv_sec>UINT64_MAX/1000-1)return -1;
 *ms=(uint64_t)t.tv_sec*1000+(uint64_t)t.tv_nsec/1000000;return 0;
}
#include "epoch_store.h"
static aegis_reply reject(const aegis_state *s,uint64_t code){
 aegis_reply r={0};r.code=code;r.epoch=s->words[1];r.total=s->spent[0]+s->spent[1];return r;
}
/* Read-only status: observer may query guard, no state mutation or budget refund. */
static aegis_reply status_reply(const aegis_state *s,int guard,uint64_t actor,uint64_t epoch,uint64_t now){
 if(actor!=s->words[guard?4:5])return reject(s,AEGIS_AUTH);
 if(epoch!=s->words[1])return reject(s,2);
 if(now<s->last_now)return reject(s,AEGIS_LOCKED);
 uint64_t context=s->obs_seq==0?0:(s->obs_safe!=1?2:(now-s->obs_at>=s->words[11]?3:1));
 aegis_reply r={0};r.code=AEGIS_OK;r.epoch=epoch;r.token=s->obs_seq;r.subject=s->locked;
 r.amount=s->reserved[0]+s->reserved[1];r.revision=context;r.deadline=now;r.total=s->spent[0]+s->spent[1];return r;
}
static int connect_peer(uint64_t pid,uint64_t chid,uint64_t type){
 if(pid==0||pid>INT_MAX||chid>INT_MAX)return -1;
 int coid=ConnectAttach(0,(pid_t)pid,(int)chid,_NTO_SIDE_CHANNEL,_NTO_COF_CLOEXEC);
 if(coid<0)return -1;
 struct _server_info info;
 if(ConnectServerInfo(0,coid,&info)!=coid||info.pid!=(pid_t)pid||info.chid!=(int)chid||(info.flags&_NTO_COF_DEAD)||info.type_id!=type){ConnectDetach(coid);return -1;}
 return coid;
}
static aegis_reply mediate(aegis_state *s,int peer,uint64_t actor,const aegis_request *q,uint64_t now){
 aegis_reply r=aegis_reserve(s,actor,q->epoch,q->sequence,q->amount,now);
 if(r.code!=AEGIS_OK)return r;
 if(monotonic(&now)<0){aegis_lock(s);return reject(s,AEGIS_LOCKED);}
 r=aegis_dispatch(s,r.token,now);if(r.code!=AEGIS_OK)return r;
 aegis_request message={0};message.op=AEGIS_APPLY;message.epoch=r.epoch;message.grant=r;
 aegis_reply ack={0};
 if(monotonic(&now)<0||now>=r.deadline)return aegis_settle(s,r.token,0,ack);
 uint64_t ns=(r.deadline-now)*UINT64_C(1000000);
 /* TimerTimeout must be immediately followed by MsgSend. No _NTO_CHF_UNBLOCK on peer. */
 if(TimerTimeout(CLOCK_MONOTONIC,_NTO_TIMEOUT_SEND|_NTO_TIMEOUT_REPLY,NULL,&ns,NULL)<0)return aegis_settle(s,r.token,0,ack);
 long rc=MsgSend(peer,&message,sizeof(message),&ack,sizeof(ack));
 return aegis_settle(s,r.token,rc==0?1:0,ack);
}
int main(int argc,char **argv){
 if(argc<6){fprintf(stderr,"usage: %s actuator POLICY PUB SIG STATE_DIR | guard POLICY PUB SIG STATE_DIR ACT_PID ACT_CHID\n",argv[0]);return 2;}
 int guard=strcmp(argv[1],"guard")==0;
 if((guard&&argc!=8)||(!guard&&(argc!=6||strcmp(argv[1],"actuator")!=0)))return 2;
 uint8_t bytes[104],key[32],sig[64];aegis_state s={0};
 if(aegis_state_size()!=sizeof(s)||aegis_state_align()!=_Alignof(aegis_state)||read_exact(argv[2],bytes,sizeof(bytes))||read_exact(argv[3],key,sizeof(key))||read_exact(argv[4],sig,sizeof(sig))||aegis_init(&s,&bytes,&key,&sig)!=AEGIS_OK){fprintf(stderr,"invalid signed policy or ABI\n");return 3;}
 if(geteuid()==0||getegid()==0||secpol_type_id()!=s.words[guard?5:6]){fprintf(stderr,"service security type or non-root launch rejected\n");return 4;}
 printf("IDENTITY %s uid=%u gid=%u type=%u\n",argv[1],(unsigned)geteuid(),(unsigned)getegid(),(unsigned)secpol_type_id());fflush(stdout);
 int peer=-1;
 if(guard){uint64_t pid,chid;if(num(argv[6],&pid)||num(argv[7],&chid)||(peer=connect_peer(pid,chid,s.words[6]))<0){fprintf(stderr,"actuator connection/type rejected\n");return 4;}}
 int role_lock=lock_role(argv[5],argv[1]);
 if(role_lock<0||claim_epoch(argv[5],argv[1],s.words[1])<0){fprintf(stderr,"epoch unavailable or persistence failed; remain closed\n");return 5;}
 /* No unblock flag: a timed-out client may leave an uncertain effect, handled by the guard. */
 int chid=ChannelCreate(0);if(chid<0){perror("ChannelCreate");return 6;}
 printf("READY %s pid=%ld chid=%d epoch=%" PRIu64 "\n",argv[1],(long)getpid(),chid,s.words[1]);fflush(stdout);
 for(;;){
  aegis_request q={0};struct _msg_info info={0};
  int rcvid=MsgReceive(chid,&q,sizeof(q),&info);
  if(rcvid<0){if(errno==EINTR)continue;break;}
  if(rcvid==0)continue; /* no control semantics assigned to pulses */
  aegis_reply r=reject(&s,AEGIS_INVALID);uint64_t now;
  if(info.msglen!=(ssize_t)sizeof(q)||info.srcmsglen!=(ssize_t)sizeof(q)||info.dstmsglen!=(ssize_t)sizeof(r)){MsgError(rcvid,EINVAL);continue;}
  if(monotonic(&now)<0){aegis_lock(&s);r=reject(&s,AEGIS_LOCKED);}
  else if(q.op==AEGIS_STATUS&&q.sequence==0&&q.amount==0)r=status_reply(&s,guard,info.type_id,q.epoch,now);
  else if(guard&&q.op==AEGIS_OBSERVE)r=aegis_observe(&s,info.type_id,q.epoch,q.sequence,q.amount,now);
  else if(guard&&q.op==AEGIS_COMMAND)r=mediate(&s,peer,info.type_id,&q,now);
  else if(!guard&&q.op==AEGIS_APPLY&&q.epoch==q.grant.epoch)r=aegis_apply(&s,info.type_id,q.grant,now);
  if(!aegis_invariant(&s)){aegis_lock(&s);r=reject(&s,AEGIS_LOCKED);}
  /* A failed controller reply cannot refund an already committed effect. */
  (void)MsgReply(rcvid,0,&r,sizeof(r));
 }
 aegis_lock(&s);if(peer>=0)ConnectDetach(peer);ChannelDestroy(chid);close(role_lock);return 7;
}
