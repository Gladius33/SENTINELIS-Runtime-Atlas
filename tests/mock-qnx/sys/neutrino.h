/* Synthetic ABI declarations for host C syntax and adapter tests only.
 * Values are invented fixtures, not SDK headers and not QNX evidence. */
#ifndef MOCK_NEUTRINO_H
#define MOCK_NEUTRINO_H
#include <sys/types.h>
#include <stdint.h>
#include <stddef.h>
#include <signal.h>
#include <time.h>
#define _NTO_SIDE_CHANNEL 1
#define _NTO_COF_CLOEXEC 2
#define _NTO_COF_DEAD 4
#define _NTO_TIMEOUT_SEND 8
#define _NTO_TIMEOUT_REPLY 16
struct _msg_info{ssize_t msglen,srcmsglen,dstmsglen;uint32_t type_id;};
struct _server_info{pid_t pid;int chid;unsigned flags;uint32_t type_id;};
int ConnectAttach(unsigned,pid_t,int,unsigned,int);
int ConnectServerInfo(pid_t,int,struct _server_info *);
int ConnectDetach(int);
int TimerTimeout(clockid_t,int,const struct sigevent *,const uint64_t *,uint64_t *);
long MsgSend(int,const void *,size_t,void *,size_t);
int MsgReceive(int,void *,size_t,struct _msg_info *);
int MsgReply(int,long,const void *,size_t);
int MsgError(int,int);
int ChannelCreate(unsigned);
int ChannelDestroy(int);
#endif
