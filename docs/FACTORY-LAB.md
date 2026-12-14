# Live industrial lab — simulation checklist

This is a fictional beverage plant using real product references where documented. No physical machinery is present. One QNX 8 guest executes 25 native C workers with evolving synthetic values; six logical QNX endpoints are declared, not six separate OS instances. 281 records include site, sectors, areas, machines and components. SIM serials and TEST-NET-1 IP addresses are declared only; no IP aliases or industrial protocol emulation are installed; the native worker binds a real read-only TCP listener for each IP asset on 127.0.0.1, port 20000 plus the last octet of the declared address. TCP greetings are lab-specific, not PROFINET or EtherCAT. No claim of compatibility between specific equipment or fieldbus configuration, no actual safety function. The lab demonstrates discovery integration and hierarchical UX, not a complete plant digital twin.

## Setup
- [ ] Use a disposable QNX 8 guest and an authorized non-root account.
- [ ] Verify SSH host key independently. Cross-compile `qnx/lab/factory_worker.c` with the licensed QNX SDK (`qcc -Vgcc_ntox86_64 -std=c11 -O2 -Wall -Wextra -Werror -o factory-worker qnx/lab/factory_worker.c -lsocket`). Over the verified SSH connection, create a private `$HOME/.aegis-factory-upload` directory on the guest and transfer the binary as `worker`, mode 700. Stream `scripts/provision_factory_lab.sh` to `sh -s` on the same connection. It moves the worker into a private lab directory and starts finite-life native processes. No machine-specific paths.
- [ ] Open a fresh Studio tab; confirm no topology is loaded.
- [ ] Enter your SSH endpoint, authorized key path, port and timeout; select industrial; click Discover QNX.
- [ ] Verify real process and network probe results separately from factory metadata. Check `factory_sockets` for 94 loopback listeners (if netstat is available); do not claim independent IP hosts. A listening socket is not authenticated device identity.
- [ ] Verify live PID claims against pidin; rescan after five seconds, check changed LIVE tick in factory_lab probe.
- [ ] Verify 281 records, 10 sectors, 25 machine cells and 6 logical QNX services.
- [ ] Navigate site > production > line 1 transport > machine; inspect local sensor and network controller/drive; verify serial, address and connection badges.
- [ ] Search descendants by model or serial; filter network vs local; verify no overlap, wrapping, scrolling, return via breadcrumbs.
- [ ] Select controller as controller, temperature sensor as sensor, drive as actuator, QNX service as service; declare dependency intentionally; export subject draft and check IDs.
- [ ] Export inventory and inspect provenance. Enrich topology separately; no declared relation becomes observed automatically.
- [ ] Import `scripts/audit_factory_lab.sh` into Custom scripts, review its exact text and SHA-256, explicitly authorize once; verify counts, two samples six seconds apart, process and socket output. Check review invalidation on edit. If QNX timeout is unavailable the existing Studio guard must refuse execution; run the read-only script directly over verified SSH instead.
- [ ] Stop workers via provisioning script argument `stop`; wait five seconds; rescan and verify no live mapping. Manifest remains for evidence; remove only manually after review.
- [ ] Record screenshots and limitations. Compare your observations with the [reported guest measurements](../README.md#evidence-and-limits).

## Product references (examples, not an installed bill of materials)
- Siemens CPU 1516-3 PN/DP: https://sieportal.siemens.com/en-il/products-services/10204211
- ABB IRB 460: https://www.abb.com/global/en/areas/robotics/products/robots/articulated-robots/medium-robots/irb-460
- ifm TA2405: https://media.ifm.com/dam/f8af7369-117b-450b-bd79-dacc6c1e3ebd/Original/TA2405-01_EN-GB.pdf
- Endress+Hauser Cerabar PMP51B: https://www.endress.com/en/field-instruments-overview/pressure/pressure-transmitter-cerabar-pmp51b
- Siemens SINAMICS G120: https://www.siemens.com/fr-fr/products/sinamics/g120/
- Siemens TP700 Comfort: https://support.industry.siemens.com/cs/attachments/70155469/70155469_SINAMICS_G120_PN_at_S7-1200_DOC_V21_en.pdf
- Siemens OP720: https://sid.siemens.com/v/u/A6V10248351

Generic reference machine/component labels intentionally avoid invented manufacturer model numbers. Network labels use documentation-only addresses; bus port labels are simulated. No scan outside the guest, no hardware control. ABB IRB 360 FlexPicker: https://one.robotics.abb.com/en/robots/p/IRB-360 ; Krones SynCo/PalCo: https://www.krones.com/en/products/filling-and-packing-technology/single-machines/conveyors/ . Additional references: Krones PET line https://www.krones.com/en/company/press/krones-magazine/reference/multifunctional-pet-line/ ; METTLER TOLEDO C35 WD https://www.mt.com/gb/en/home/products/Product-Inspection_1/checkweighing/C35-Washdown.html ; Atlas Copco https://www.atlascopco.com/fr-fr/compressors/products/Air-compressor/rotary-screw-compressor/ga-series ; SICK WTB4-3P3214S59 https://www.sick.com/1052261 ; Beckhoff EtherCAT https://www.beckhoff.com/fr-fr/products/i-o/ethercat-terminals/tabular-product-overview/ ; Microchip MCP2515 https://www.microchip.com/en-us/product/MCP2515 ; TI MAX3232 https://www.ti.com/product/MAX3232 ; Siemens SCALANCE XC208 https://sieportal.siemens.com/en-ae/products-services/10037260?tree=CatalogTree .
