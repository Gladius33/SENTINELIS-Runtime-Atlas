/* Three simulated stages, one monotonic clock, actual POSIX pipe handoffs.
 * No physical actuator, no kernel trace correlation claim. */
#define _POSIX_C_SOURCE 200809L
#include <errno.h>
#include <inttypes.h>
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>
typedef struct { uint64_t id; } message;
typedef struct { int in,out; uint64_t received,finished,id; } stage;
static uint64_t origin;
static void fail(void){perror("chain probe");exit(1);}
static uint64_t clock_ns(void){struct timespec t;if(clock_gettime(CLOCK_MONOTONIC,&t))fail();return (uint64_t)t.tv_sec*1000000000ULL+(uint64_t)t.tv_nsec;}
static uint64_t now(void){return clock_ns()-origin;}
static void sleep_ms(unsigned ms){struct timespec t={ms/1000,(long)(ms%1000)*1000000L};while(nanosleep(&t,&t)){if(errno!=EINTR)fail();}}
static void transfer(int fd,void *buf,size_t len,int writing){char *p=buf;while(len){ssize_t n=writing?write(fd,p,len):read(fd,p,len);if(n<0&&errno==EINTR)continue;if(n<=0)fail();p+=n;len-=(size_t)n;}}
static void *worker(void *arg){stage *s=arg;message m;transfer(s->in,&m,sizeof m,0);s->received=now();s->id=m.id;sleep_ms(20);s->finished=now();if(s->out>=0)transfer(s->out,&m,sizeof m,1);return NULL;}
int main(int argc,char **argv){
 if(argc!=2||(strcmp(argv[1],"baseline")&&strcmp(argv[1],"late")))return 2;
 int late=!strcmp(argv[1],"late"),p[2],q[2];if(pipe(p)||pipe(q))fail();
 stage s[3]={{-1,p[1],0,0,1},{p[0],q[1],0,0,0},{q[0],-1,0,0,0}};pthread_t c,a;
 origin=clock_ns(); /* Set before creating workers. */
 if(pthread_create(&c,NULL,worker,&s[1])||pthread_create(&a,NULL,worker,&s[2]))return 1;
 uint64_t expected=now()+20000000ULL, release=origin+expected;
 struct timespec wake={(time_t)(release/1000000000ULL),(long)(release%1000000000ULL)};
 int rc;do{rc=clock_nanosleep(CLOCK_MONOTONIC,TIMER_ABSTIME,&wake,NULL);}while(rc==EINTR);
 if(rc){errno=rc;fail();}
 s[0].received=now();sleep_ms(late?75:15);s[0].finished=now();
 message m={1};transfer(p[1],&m,sizeof m,1);
 if(pthread_join(c,NULL)||pthread_join(a,NULL))return 1;
 const char *ids[]={"lab:l1-conv-m1-presence1","lab:l1-conv-m1-plc","lab:l1-conv-m1-drive"};
#ifdef __QNXNTO__
 const char *source="qnx8-application";
#else
 const char *source="host-posix";
#endif
 printf("{\"schema\":\"qnx.chain-trace/v1\",\"origin\":\"%s\",\"run_id\":\"%s-%" PRIu64 "\",\"correlation_id\":\"event-1\",\"clock_domain\":\"monotonic-%" PRIu64 "\",\"expected_ns\":%" PRIu64 ",\"global_budget_ns\":100000000,\"publication_budget_ns\":20000000,\"stages\":[",source,argv[1],origin,origin,expected);
 for(int i=0;i<3;i++)printf("%s{\"node_id\":\"%s\",\"correlation_id\":\"event-%" PRIu64 "\",\"clock_domain\":\"monotonic-%" PRIu64 "\",\"received_ns\":%" PRIu64 ",\"finished_ns\":%" PRIu64 ",\"budget_ns\":%d}",i?",":"",ids[i],s[i].id,origin,s[i].received,s[i].finished,i?30000000:20000000);
 puts("]}");return 0;
}
