/* Lab-only QNX/POSIX simulator. No control commands, only read-only loopback telemetry. */
#define _POSIX_C_SOURCE 200809L
#include <arpa/inet.h>
#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <time.h>
#include <unistd.h>
#define MAX_PORTS 16
static int path(char *out,size_t cap,const char *base,const char *name,const char *suffix){
 int n=snprintf(out,cap,"%s/%s%s",base,name,suffix);
 return n>=0 && (size_t)n<cap ? 0:-1;
}
static int publish(const char *tmp,const char *live,const char *id,unsigned long tick){
 FILE *f=fopen(tmp,"w");if(!f)return -1;
 int bad=fprintf(f,"LIVE|%s|%ld|%lu|%lu\n",id,(long)getpid(),tick,20+tick%17)<0;
 if(fclose(f)!=0)bad=1;
 return bad?-1:rename(tmp,live);
}
static int listen_port(unsigned short port){
 int fd=socket(AF_INET,SOCK_STREAM,0);if(fd<0)return -1;
 struct sockaddr_in addr;memset(&addr,0,sizeof(addr));
 addr.sin_family=AF_INET;addr.sin_port=htons(port);addr.sin_addr.s_addr=htonl(INADDR_LOOPBACK);
 if(fcntl(fd,F_SETFL,O_NONBLOCK)<0||bind(fd,(struct sockaddr*)&addr,sizeof(addr))<0||listen(fd,8)<0){close(fd);return -1;}
 return fd;
}
int main(int argc,char **argv){
 if(argc<3||argc>3+MAX_PORTS||strlen(argv[2])>64||strspn(argv[2],"abcdefghijklmnopqrstuvwxyz0123456789-")!=strlen(argv[2]))return 2;
 char tmp[1024],live[1024],stop[1024];
 if(path(tmp,sizeof(tmp),argv[1],argv[2],".tmp")||path(live,sizeof(live),argv[1],argv[2],".live")||path(stop,sizeof(stop),argv[1],"stop",""))return 2;
 struct pollfd fds[MAX_PORTS];unsigned count=0;int status=1;
 if(signal(SIGPIPE,SIG_IGN)==SIG_ERR)return 1;
 for(int i=3;i<argc;i++){
  char *end=NULL;long port=strtol(argv[i],&end,10);
  if(!end||*end||port<20001||port>20254)goto done;
  int fd=listen_port((unsigned short)port);if(fd<0){perror("listen");goto done;}
  fds[count].fd=fd;fds[count].events=POLLIN;count++;
 }
 struct timespec begin,now;
 if(clock_gettime(CLOCK_MONOTONIC,&begin)!=0)goto done;
 unsigned long previous=0;
 while(access(stop,F_OK)!=0){
  if(clock_gettime(CLOCK_MONOTONIC,&now)!=0)goto done;
  time_t seconds=now.tv_sec-begin.tv_sec;
  if(seconds>=28800)break;
  unsigned long tick=(unsigned long)(seconds/5)+1;
  if(tick!=previous){if(publish(tmp,live,argv[2],tick)!=0)goto done;previous=tick;}
  int ready=poll(fds,count,1000);
  if(ready<0){if(errno==EINTR)continue;goto done;}
  for(unsigned i=0;i<count;i++)if(fds[i].revents&POLLIN){
   int client=accept(fds[i].fd,NULL,NULL);if(client<0)continue;
   if(fcntl(client,F_SETFL,O_NONBLOCK)>=0){
    char response[160];int n=snprintf(response,sizeof(response),"AEGIS-LAB/1 %s %lu\n",argv[2],tick);
    if(n>0&&(size_t)n<sizeof(response))(void)send(client,response,(size_t)n,0);
   }
   close(client);
  }
 }
 status=0;
done:
 unlink(tmp);unlink(live);
 for(unsigned i=0;i<count;i++)close(fds[i].fd);
 return status;
}
