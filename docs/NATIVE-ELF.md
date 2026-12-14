# Native executable review on QNX SDP 8

The x86-64 lab build uses the GCC 12.2.0 QNX variant with qcc and a Rust static library for the server. Both dynamically linked executables request the QNX 64-bit loader and depend on libsecpol, libc and libgcc_s. The build log retains the linker warning about the missing `.note.GNU-stack` section in the SDK termination object `crtn.o`. Keep this warning visible in build reviews.

| Evidence | Server | Client |
|---|---|---|
| GNU stack program header | RWE | Absent |
| QNX stack note | Executable no | Executable no |
| Loadable segments | R-X and RW- | R-X and RW- |
| ELF relocation and binding | GNU_RELRO, BIND_NOW, PIE | GNU_RELRO, BIND_NOW, PIE |
| Stack canary reference | Present | Present |
| Runtime search path overrides | None | None |
| FORTIFY coverage | Unknown | Unknown |

For the two long-lived server instances, QNX reported a stack protection value of `0x03` in `/proc/PID/pmap`. This means read and write, with execute clear. The `maxprot` field describes a ceiling. It does not report active permissions. None of the observed mappings combined write and execute. These were point-in-time observations on the simulator. The short-lived client was reviewed statically. A canary reference does not establish coverage of every function. Resolve the residual linker warning with the SDK toolchain owner before making claims for other toolchains or targets.

For a new build, use the SDK readelf directly on each quoted path and compare the program headers, dynamic flags, symbols and QNX note. Review the [QNX hardening checks](https://www.qnx.com/developers/docs/8.0/com.qnx.doc.neutrino.utilities/topic/q/qchecksec.html), [stack defaults](https://www.qnx.com/developers/docs/8.0/com.qnx.doc.security.system/topic/manual/security_features.html) and [mapping fields](https://www.qnx.com/developers/docs/8.0/com.qnx.doc.neutrino.sys_arch/topic/pmap.html). In this SDK the qchecksec wrapper can split a resolved path containing spaces. A result classifying either executable as a shared library should trigger a direct check with the target readelf.

```sh
for f in aegis-client aegis-server
do
    ntox86_64-readelf -Whldn "$f"
    ntox86_64-readelf -Ws "$f" | grep '__stack_chk_fail'
done
```
