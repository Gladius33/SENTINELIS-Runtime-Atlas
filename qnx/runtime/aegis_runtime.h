#ifndef AEGIS_RUNTIME_H
#define AEGIS_RUNTIME_H
#include <stdint.h>
#include <stddef.h>
#define AEGIS_OK UINT64_C(0)
#define AEGIS_AUTH UINT64_C(1)
#define AEGIS_INVALID UINT64_C(7)
#define AEGIS_LOCKED UINT64_C(8)
#define AEGIS_UNCERTAIN UINT64_C(11)
#define AEGIS_OBSERVE UINT64_C(1)
#define AEGIS_COMMAND UINT64_C(2)
#define AEGIS_APPLY UINT64_C(3)
#define AEGIS_STATUS UINT64_C(4)
typedef struct {uint64_t token,subject,amount,revision,deadline,phase;} aegis_grant;
typedef struct {uint64_t words[13],last_now,obs_seq,obs_at,obs_safe,locked,spent[2],reserved[2],last_seq[2],next_token,last_applied; aegis_grant pending[8];} aegis_state;
typedef struct {uint64_t code,epoch,token,subject,amount,revision,deadline,total;} aegis_reply;
typedef struct {uint64_t op,epoch,sequence,amount; aegis_reply grant;} aegis_request;
_Static_assert(sizeof(aegis_reply)==64,"reply ABI");
_Static_assert(sizeof(aegis_request)==96,"request ABI");
size_t aegis_state_size(void);
size_t aegis_state_align(void);
uint64_t aegis_init(aegis_state *,const uint8_t (*)[104],const uint8_t (*)[32],const uint8_t (*)[64]);
aegis_reply aegis_observe(aegis_state *,uint64_t,uint64_t,uint64_t,uint64_t,uint64_t);
aegis_reply aegis_reserve(aegis_state *,uint64_t,uint64_t,uint64_t,uint64_t,uint64_t);
aegis_reply aegis_dispatch(aegis_state *,uint64_t,uint64_t);
aegis_reply aegis_settle(aegis_state *,uint64_t,uint64_t,aegis_reply);
aegis_reply aegis_apply(aegis_state *,uint64_t,aegis_reply,uint64_t);
void aegis_lock(aegis_state *);
uint64_t aegis_invariant(const aegis_state *);
#endif
