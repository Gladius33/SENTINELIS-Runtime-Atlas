#!/bin/sh
# Disposable QNX 8 lab. No root, real network changes, physical IO or security-policy activation.
set -eu
[ "$(uname -s)" = QNX ] || { echo "QNX only" >&2; exit 1; }
case "$(uname -r)" in 8|8.*) ;; *) exit 1;; esac
umask 077
LAB="$HOME/.aegis-factory-lab"
if [ "${1:-}" = stop ]; then
  [ -d "$LAB" ] && : > "$LAB/stop"
  echo "Stop requested; workers exit within five seconds. Restart only after they exit."
  exit 0
fi
[ "$(id -u)" != 0 ] || { echo "Use a normal lab account" >&2; exit 1; }
command -v nohup >/dev/null
UPLOAD="$HOME/.aegis-factory-upload"
[ -f "$UPLOAD/worker" ] && [ -x "$UPLOAD/worker" ] || { echo "Upload the native QNX factory worker first" >&2; exit 1; }
mkdir "$LAB" || { echo "Lab already exists; stop it and retain evidence before removing it manually" >&2; exit 1; }
trap 'touch "$LAB/stop"' 0
mv "$UPLOAD/worker" "$LAB/worker"
rmdir "$UPLOAD"
cat > "$LAB/manifest.tmp" <<'MANIFEST'
FACTORY_LAB_V1
plant|-|site|Rivermill Beverage Plant|-|-|-|-|-
receiving|plant|sector|Receiving & raw materials|-|-|-|-|-
warehouse|receiving|area|Packaging reception|-|-|-|-|-
warehouse-m1|warehouse|machine|Conveyor warehouse|Krones|SynCo|SIM-00001|-|-
warehouse-m1-switch|warehouse-m1|switch|Sector access switch|Siemens|SCALANCE XC208|SIM-00232|Ethernet|192.0.2.83
warehouse-m1-plc|warehouse-m1|controller|Machine controller|Siemens|SIMATIC CPU 1516-3 PN/DP|SIM-00002|PROFINET|192.0.2.1
warehouse-m1-hmi|warehouse-m1|hmi|Operator panel|Siemens|TP700 Comfort|SIM-00003|PROFINET|192.0.2.2
warehouse-m1-presence1|warehouse-m1|sensor|Presence detector 1|SICK|WTB4-3P3214S59|SIM-00004|Digital IO|DI 1
warehouse-m1-presence2|warehouse-m1|sensor|Presence detector 2|SICK|WTB4-3P3214S59|SIM-00005|Digital IO|DI 2
warehouse-m1-presence3|warehouse-m1|sensor|Presence detector 3|SICK|WTB4-3P3214S59|SIM-00006|Digital IO|DI 3
warehouse-m1-drive|warehouse-m1|actuator|Drive controller|Siemens|SINAMICS G120|SIM-00007|PROFINET|192.0.2.3
warehouse-m1-encoder|warehouse-m1|sensor|Speed feedback|Lab component|Incremental encoder|SIM-00008|Encoder|counter 1
tanks|receiving|area|Raw material tanks|-|-|-|-|-
tanks-m1|tanks|machine|Tank skid tanks|Lab assembly|Reference machine|SIM-00009|-|-
tanks-m1-plc|tanks-m1|controller|Machine controller|Siemens|SIMATIC CPU 1516-3 PN/DP|SIM-00010|PROFINET|192.0.2.4
tanks-m1-hmi|tanks-m1|hmi|Operator panel|Siemens|TP700 Comfort|SIM-00011|PROFINET|192.0.2.5
tanks-m1-temp1|tanks-m1|sensor|Temperature 1|ifm|TA2405|SIM-00012|IO-Link|port 1
tanks-m1-temp2|tanks-m1|sensor|Temperature 2|ifm|TA2405|SIM-00013|IO-Link|port 2
tanks-m1-temp3|tanks-m1|sensor|Temperature 3|ifm|TA2405|SIM-00014|IO-Link|port 3
tanks-m1-pressure1|tanks-m1|sensor|Pressure 1|Endress+Hauser|Cerabar PMP51B|SIM-00015|4-20 mA|AI 1
tanks-m1-pressure2|tanks-m1|sensor|Pressure 2|Endress+Hauser|Cerabar PMP51B|SIM-00016|4-20 mA|AI 2
tanks-m1-drive|tanks-m1|actuator|Pump/fan drive|Siemens|SINAMICS G120|SIM-00017|PROFINET|192.0.2.6
process|plant|sector|Preparation & process|-|-|-|-|-
water|process|area|Water treatment|-|-|-|-|-
water-m1|water|machine|Filtration skid water|Lab assembly|Reference machine|SIM-00018|-|-
water-m1-switch|water-m1|switch|Sector access switch|Siemens|SCALANCE XC208|SIM-00233|Ethernet|192.0.2.84
water-m1-plc|water-m1|controller|Machine controller|Siemens|SIMATIC CPU 1516-3 PN/DP|SIM-00019|PROFINET|192.0.2.7
water-m1-hmi|water-m1|hmi|Operator panel|Siemens|TP700 Comfort|SIM-00020|PROFINET|192.0.2.8
water-m1-temp1|water-m1|sensor|Temperature 1|ifm|TA2405|SIM-00021|IO-Link|port 1
water-m1-temp2|water-m1|sensor|Temperature 2|ifm|TA2405|SIM-00022|IO-Link|port 2
water-m1-temp3|water-m1|sensor|Temperature 3|ifm|TA2405|SIM-00023|IO-Link|port 3
water-m1-pressure1|water-m1|sensor|Pressure 1|Endress+Hauser|Cerabar PMP51B|SIM-00024|4-20 mA|AI 1
water-m1-pressure2|water-m1|sensor|Pressure 2|Endress+Hauser|Cerabar PMP51B|SIM-00025|4-20 mA|AI 2
water-m1-drive|water-m1|actuator|Pump/fan drive|Siemens|SINAMICS G120|SIM-00026|PROFINET|192.0.2.9
mix|process|area|Mixing and dosing|-|-|-|-|-
mix-m1|mix|machine|Dosing skid mix|Lab assembly|Reference machine|SIM-00027|-|-
mix-m1-plc|mix-m1|controller|Machine controller|Siemens|SIMATIC CPU 1516-3 PN/DP|SIM-00028|PROFINET|192.0.2.10
mix-m1-qnx|mix-m1|qnx|Logical QNX service|QNX|QNX 8.0 simulated endpoint|SIM-00029|Ethernet|192.0.2.11
mix-m1-qnx-can|mix-m1-qnx|controller|CAN interface controller|Microchip|MCP2515|SIM-00217|SPI|CS 0
mix-m1-qnx-uart|mix-m1-qnx|controller|RS-232 transceiver|Texas Instruments|MAX3232|SIM-00218|UART|UART 1
mix-m1-hmi|mix-m1|hmi|Operator panel|Siemens|TP700 Comfort|SIM-00030|PROFINET|192.0.2.12
mix-m1-temp1|mix-m1|sensor|Temperature 1|ifm|TA2405|SIM-00031|IO-Link|port 1
mix-m1-temp2|mix-m1|sensor|Temperature 2|ifm|TA2405|SIM-00032|IO-Link|port 2
mix-m1-temp3|mix-m1|sensor|Temperature 3|ifm|TA2405|SIM-00033|IO-Link|port 3
mix-m1-pressure1|mix-m1|sensor|Pressure 1|Endress+Hauser|Cerabar PMP51B|SIM-00034|4-20 mA|AI 1
mix-m1-pressure2|mix-m1|sensor|Pressure 2|Endress+Hauser|Cerabar PMP51B|SIM-00035|4-20 mA|AI 2
mix-m1-drive|mix-m1|actuator|Pump/fan drive|Siemens|SINAMICS G120|SIM-00036|PROFINET|192.0.2.13
heat|process|area|Pasteurisation|-|-|-|-|-
heat-m1|heat|machine|Thermal skid heat|Lab assembly|Reference machine|SIM-00037|-|-
heat-m1-plc|heat-m1|controller|Machine controller|Siemens|SIMATIC CPU 1516-3 PN/DP|SIM-00038|PROFINET|192.0.2.14
heat-m1-hmi|heat-m1|hmi|Operator panel|Siemens|TP700 Comfort|SIM-00039|PROFINET|192.0.2.15
heat-m1-temp1|heat-m1|sensor|Temperature 1|ifm|TA2405|SIM-00040|IO-Link|port 1
heat-m1-temp2|heat-m1|sensor|Temperature 2|ifm|TA2405|SIM-00041|IO-Link|port 2
heat-m1-temp3|heat-m1|sensor|Temperature 3|ifm|TA2405|SIM-00042|IO-Link|port 3
heat-m1-pressure1|heat-m1|sensor|Pressure 1|Endress+Hauser|Cerabar PMP51B|SIM-00043|4-20 mA|AI 1
heat-m1-pressure2|heat-m1|sensor|Pressure 2|Endress+Hauser|Cerabar PMP51B|SIM-00044|4-20 mA|AI 2
heat-m1-drive|heat-m1|actuator|Pump/fan drive|Siemens|SINAMICS G120|SIM-00045|PROFINET|192.0.2.16
cip|process|area|Cleaning in place|-|-|-|-|-
cip-m1|cip|machine|CIP skid cip|Lab assembly|Reference machine|SIM-00046|-|-
cip-m1-plc|cip-m1|controller|Machine controller|Siemens|SIMATIC CPU 1516-3 PN/DP|SIM-00047|PROFINET|192.0.2.17
cip-m1-hmi|cip-m1|hmi|Operator panel|Siemens|TP700 Comfort|SIM-00048|PROFINET|192.0.2.18
cip-m1-temp1|cip-m1|sensor|Temperature 1|ifm|TA2405|SIM-00049|IO-Link|port 1
cip-m1-temp2|cip-m1|sensor|Temperature 2|ifm|TA2405|SIM-00050|IO-Link|port 2
cip-m1-temp3|cip-m1|sensor|Temperature 3|ifm|TA2405|SIM-00051|IO-Link|port 3
cip-m1-pressure1|cip-m1|sensor|Pressure 1|Endress+Hauser|Cerabar PMP51B|SIM-00052|4-20 mA|AI 1
cip-m1-pressure2|cip-m1|sensor|Pressure 2|Endress+Hauser|Cerabar PMP51B|SIM-00053|4-20 mA|AI 2
cip-m1-drive|cip-m1|actuator|Pump/fan drive|Siemens|SINAMICS G120|SIM-00054|PROFINET|192.0.2.19
production|plant|sector|Production|-|-|-|-|-
l1-fill|production|area|Line 1 filling|-|-|-|-|-
l1-fill-m1|l1-fill|machine|Filler l1-fill|Krones|Modulfill VFS|SIM-00055|-|-
l1-fill-m1-switch|l1-fill-m1|switch|Sector access switch|Siemens|SCALANCE XC208|SIM-00234|Ethernet|192.0.2.85
l1-fill-m1-plc|l1-fill-m1|controller|Machine controller|Siemens|SIMATIC CPU 1516-3 PN/DP|SIM-00056|PROFINET|192.0.2.20
l1-fill-m1-qnx|l1-fill-m1|qnx|Logical QNX service|QNX|QNX 8.0 simulated endpoint|SIM-00057|Ethernet|192.0.2.21
l1-fill-m1-qnx-can|l1-fill-m1-qnx|controller|CAN interface controller|Microchip|MCP2515|SIM-00219|SPI|CS 0
l1-fill-m1-qnx-uart|l1-fill-m1-qnx|controller|RS-232 transceiver|Texas Instruments|MAX3232|SIM-00220|UART|UART 1
l1-fill-m1-hmi|l1-fill-m1|hmi|Operator panel|Siemens|TP700 Comfort|SIM-00058|PROFINET|192.0.2.22
l1-fill-m1-presence1|l1-fill-m1|sensor|Presence detector 1|SICK|WTB4-3P3214S59|SIM-00059|Digital IO|DI 1
l1-fill-m1-presence2|l1-fill-m1|sensor|Presence detector 2|SICK|WTB4-3P3214S59|SIM-00060|Digital IO|DI 2
l1-fill-m1-presence3|l1-fill-m1|sensor|Presence detector 3|SICK|WTB4-3P3214S59|SIM-00061|Digital IO|DI 3
l1-fill-m1-drive|l1-fill-m1|actuator|Drive controller|Siemens|SINAMICS G120|SIM-00062|PROFINET|192.0.2.23
l1-fill-m1-encoder|l1-fill-m1|sensor|Speed feedback|Lab component|Incremental encoder|SIM-00063|Encoder|counter 1
l1-conv|production|area|Line 1 transport|-|-|-|-|-
l1-conv-m1|l1-conv|machine|Conveyor l1-conv|Krones|SynCo|SIM-00064|-|-
l1-conv-m1-coupler|l1-conv-m1|controller|EtherCAT IO coupler|Beckhoff|EK1100|SIM-00221|EtherCAT|station 1
l1-conv-m1-di|l1-conv-m1-coupler|controller|Digital input terminal|Beckhoff|EL1809|SIM-00222|E-bus|slot 1
l1-conv-m1-do|l1-conv-m1-coupler|controller|Digital output terminal|Beckhoff|EL2809|SIM-00223|E-bus|slot 2
l1-conv-m1-plc|l1-conv-m1|controller|Machine controller|Siemens|SIMATIC CPU 1516-3 PN/DP|SIM-00065|PROFINET|192.0.2.24
l1-conv-m1-hmi|l1-conv-m1|hmi|Operator panel|Siemens|TP700 Comfort|SIM-00066|PROFINET|192.0.2.25
l1-conv-m1-presence1|l1-conv-m1|sensor|Presence detector 1|SICK|WTB4-3P3214S59|SIM-00067|Digital IO|DI 1
l1-conv-m1-presence2|l1-conv-m1|sensor|Presence detector 2|SICK|WTB4-3P3214S59|SIM-00068|Digital IO|DI 2
l1-conv-m1-presence3|l1-conv-m1|sensor|Presence detector 3|SICK|WTB4-3P3214S59|SIM-00069|Digital IO|DI 3
l1-conv-m1-drive|l1-conv-m1|actuator|Drive controller|Siemens|SINAMICS G120|SIM-00070|PROFINET|192.0.2.26
l1-conv-m1-encoder|l1-conv-m1|sensor|Speed feedback|Lab component|Incremental encoder|SIM-00071|Encoder|counter 1
l1-label|production|area|Line 1 labelling|-|-|-|-|-
l1-label-m1|l1-label|machine|Labeller l1-label|Krones|Contiroll|SIM-00072|-|-
l1-label-m1-plc|l1-label-m1|controller|Machine controller|Siemens|SIMATIC CPU 1516-3 PN/DP|SIM-00073|PROFINET|192.0.2.27
l1-label-m1-hmi|l1-label-m1|hmi|Operator panel|Siemens|TP700 Comfort|SIM-00074|PROFINET|192.0.2.28
l1-label-m1-presence1|l1-label-m1|sensor|Presence detector 1|SICK|WTB4-3P3214S59|SIM-00075|Digital IO|DI 1
l1-label-m1-presence2|l1-label-m1|sensor|Presence detector 2|SICK|WTB4-3P3214S59|SIM-00076|Digital IO|DI 2
l1-label-m1-presence3|l1-label-m1|sensor|Presence detector 3|SICK|WTB4-3P3214S59|SIM-00077|Digital IO|DI 3
l1-label-m1-drive|l1-label-m1|actuator|Drive controller|Siemens|SINAMICS G120|SIM-00078|PROFINET|192.0.2.29
l1-label-m1-encoder|l1-label-m1|sensor|Speed feedback|Lab component|Incremental encoder|SIM-00079|Encoder|counter 1
l2-fill|production|area|Line 2 filling|-|-|-|-|-
l2-fill-m1|l2-fill|machine|Filler l2-fill|Krones|Modulfill VFS|SIM-00080|-|-
l2-fill-m1-plc|l2-fill-m1|controller|Machine controller|Siemens|SIMATIC CPU 1516-3 PN/DP|SIM-00081|PROFINET|192.0.2.30
l2-fill-m1-qnx|l2-fill-m1|qnx|Logical QNX service|QNX|QNX 8.0 simulated endpoint|SIM-00082|Ethernet|192.0.2.31
l2-fill-m1-qnx-can|l2-fill-m1-qnx|controller|CAN interface controller|Microchip|MCP2515|SIM-00224|SPI|CS 0
l2-fill-m1-qnx-uart|l2-fill-m1-qnx|controller|RS-232 transceiver|Texas Instruments|MAX3232|SIM-00225|UART|UART 1
l2-fill-m1-hmi|l2-fill-m1|hmi|Operator panel|Siemens|TP700 Comfort|SIM-00083|PROFINET|192.0.2.32
l2-fill-m1-presence1|l2-fill-m1|sensor|Presence detector 1|SICK|WTB4-3P3214S59|SIM-00084|Digital IO|DI 1
l2-fill-m1-presence2|l2-fill-m1|sensor|Presence detector 2|SICK|WTB4-3P3214S59|SIM-00085|Digital IO|DI 2
l2-fill-m1-presence3|l2-fill-m1|sensor|Presence detector 3|SICK|WTB4-3P3214S59|SIM-00086|Digital IO|DI 3
l2-fill-m1-drive|l2-fill-m1|actuator|Drive controller|Siemens|SINAMICS G120|SIM-00087|PROFINET|192.0.2.33
l2-fill-m1-encoder|l2-fill-m1|sensor|Speed feedback|Lab component|Incremental encoder|SIM-00088|Encoder|counter 1
l2-conv|production|area|Line 2 transport|-|-|-|-|-
l2-conv-m1|l2-conv|machine|Conveyor l2-conv|Krones|SynCo|SIM-00089|-|-
l2-conv-m1-plc|l2-conv-m1|controller|Machine controller|Siemens|SIMATIC CPU 1516-3 PN/DP|SIM-00090|PROFINET|192.0.2.34
l2-conv-m1-hmi|l2-conv-m1|hmi|Operator panel|Siemens|TP700 Comfort|SIM-00091|PROFINET|192.0.2.35
l2-conv-m1-presence1|l2-conv-m1|sensor|Presence detector 1|SICK|WTB4-3P3214S59|SIM-00092|Digital IO|DI 1
l2-conv-m1-presence2|l2-conv-m1|sensor|Presence detector 2|SICK|WTB4-3P3214S59|SIM-00093|Digital IO|DI 2
l2-conv-m1-presence3|l2-conv-m1|sensor|Presence detector 3|SICK|WTB4-3P3214S59|SIM-00094|Digital IO|DI 3
l2-conv-m1-drive|l2-conv-m1|actuator|Drive controller|Siemens|SINAMICS G120|SIM-00095|PROFINET|192.0.2.36
l2-conv-m1-encoder|l2-conv-m1|sensor|Speed feedback|Lab component|Incremental encoder|SIM-00096|Encoder|counter 1
l2-label|production|area|Line 2 labelling|-|-|-|-|-
l2-label-m1|l2-label|machine|Labeller l2-label|Krones|Contiroll|SIM-00097|-|-
l2-label-m1-plc|l2-label-m1|controller|Machine controller|Siemens|SIMATIC CPU 1516-3 PN/DP|SIM-00098|PROFINET|192.0.2.37
l2-label-m1-hmi|l2-label-m1|hmi|Operator panel|Siemens|TP700 Comfort|SIM-00099|PROFINET|192.0.2.38
l2-label-m1-presence1|l2-label-m1|sensor|Presence detector 1|SICK|WTB4-3P3214S59|SIM-00100|Digital IO|DI 1
l2-label-m1-presence2|l2-label-m1|sensor|Presence detector 2|SICK|WTB4-3P3214S59|SIM-00101|Digital IO|DI 2
l2-label-m1-presence3|l2-label-m1|sensor|Presence detector 3|SICK|WTB4-3P3214S59|SIM-00102|Digital IO|DI 3
l2-label-m1-drive|l2-label-m1|actuator|Drive controller|Siemens|SINAMICS G120|SIM-00103|PROFINET|192.0.2.39
l2-label-m1-encoder|l2-label-m1|sensor|Speed feedback|Lab component|Incremental encoder|SIM-00104|Encoder|counter 1
packaging|plant|sector|Packaging|-|-|-|-|-
case1|packaging|area|Line 1 case packing|-|-|-|-|-
case1-m1|case1|machine|Case packer case1|Krones|Variopac Pro FS-7|SIM-00105|-|-
case1-m1-pick|case1-m1|robot|Pick-and-place robot|ABB|IRB 360 FlexPicker|SIM-00242|Ethernet|192.0.2.93
case1-m1-pick-grip|case1-m1-pick|actuator|Vacuum gripper|Lab component|Vacuum end effector|SIM-00243|Digital IO|DO 1
case1-m1-switch|case1-m1|switch|Sector access switch|Siemens|SCALANCE XC208|SIM-00235|Ethernet|192.0.2.86
case1-m1-plc|case1-m1|controller|Machine controller|Siemens|SIMATIC CPU 1516-3 PN/DP|SIM-00106|PROFINET|192.0.2.40
case1-m1-qnx|case1-m1|qnx|Logical QNX service|QNX|QNX 8.0 simulated endpoint|SIM-00107|Ethernet|192.0.2.41
case1-m1-qnx-can|case1-m1-qnx|controller|CAN interface controller|Microchip|MCP2515|SIM-00226|SPI|CS 0
case1-m1-qnx-uart|case1-m1-qnx|controller|RS-232 transceiver|Texas Instruments|MAX3232|SIM-00227|UART|UART 1
case1-m1-hmi|case1-m1|hmi|Operator panel|Siemens|TP700 Comfort|SIM-00108|PROFINET|192.0.2.42
case1-m1-presence1|case1-m1|sensor|Presence detector 1|SICK|WTB4-3P3214S59|SIM-00109|Digital IO|DI 1
case1-m1-presence2|case1-m1|sensor|Presence detector 2|SICK|WTB4-3P3214S59|SIM-00110|Digital IO|DI 2
case1-m1-presence3|case1-m1|sensor|Presence detector 3|SICK|WTB4-3P3214S59|SIM-00111|Digital IO|DI 3
case1-m1-drive|case1-m1|actuator|Drive controller|Siemens|SINAMICS G120|SIM-00112|PROFINET|192.0.2.43
case1-m1-encoder|case1-m1|sensor|Speed feedback|Lab component|Incremental encoder|SIM-00113|Encoder|counter 1
case2|packaging|area|Line 2 case packing|-|-|-|-|-
case2-m1|case2|machine|Case packer case2|Krones|Variopac Pro FS-7|SIM-00114|-|-
case2-m1-pick|case2-m1|robot|Pick-and-place robot|ABB|IRB 360 FlexPicker|SIM-00244|Ethernet|192.0.2.94
case2-m1-pick-grip|case2-m1-pick|actuator|Vacuum gripper|Lab component|Vacuum end effector|SIM-00245|Digital IO|DO 1
case2-m1-plc|case2-m1|controller|Machine controller|Siemens|SIMATIC CPU 1516-3 PN/DP|SIM-00115|PROFINET|192.0.2.44
case2-m1-hmi|case2-m1|hmi|Operator panel|Siemens|TP700 Comfort|SIM-00116|PROFINET|192.0.2.45
case2-m1-presence1|case2-m1|sensor|Presence detector 1|SICK|WTB4-3P3214S59|SIM-00117|Digital IO|DI 1
case2-m1-presence2|case2-m1|sensor|Presence detector 2|SICK|WTB4-3P3214S59|SIM-00118|Digital IO|DI 2
case2-m1-presence3|case2-m1|sensor|Presence detector 3|SICK|WTB4-3P3214S59|SIM-00119|Digital IO|DI 3
case2-m1-drive|case2-m1|actuator|Drive controller|Siemens|SINAMICS G120|SIM-00120|PROFINET|192.0.2.46
case2-m1-encoder|case2-m1|sensor|Speed feedback|Lab component|Incremental encoder|SIM-00121|Encoder|counter 1
inspect|packaging|area|Inspection|-|-|-|-|-
inspect-m1|inspect|machine|Inspection station inspect|METTLER TOLEDO|C35 WD|SIM-00122|-|-
inspect-m1-plc|inspect-m1|controller|Machine controller|Siemens|SIMATIC CPU 1516-3 PN/DP|SIM-00123|PROFINET|192.0.2.47
inspect-m1-hmi|inspect-m1|hmi|Operator panel|Siemens|TP700 Comfort|SIM-00124|PROFINET|192.0.2.48
inspect-m1-presence1|inspect-m1|sensor|Presence detector 1|SICK|WTB4-3P3214S59|SIM-00125|Digital IO|DI 1
inspect-m1-presence2|inspect-m1|sensor|Presence detector 2|SICK|WTB4-3P3214S59|SIM-00126|Digital IO|DI 2
inspect-m1-presence3|inspect-m1|sensor|Presence detector 3|SICK|WTB4-3P3214S59|SIM-00127|Digital IO|DI 3
inspect-m1-drive|inspect-m1|actuator|Drive controller|Siemens|SINAMICS G120|SIM-00128|PROFINET|192.0.2.49
inspect-m1-encoder|inspect-m1|sensor|Speed feedback|Lab component|Incremental encoder|SIM-00129|Encoder|counter 1
shipping|plant|sector|Palletising & dispatch|-|-|-|-|-
pallet1|shipping|area|Line 1 palletising|-|-|-|-|-
pallet1-m1|pallet1|machine|Palletising cell pallet1|Lab assembly|Robot cell|SIM-00130|-|-
pallet1-m1-switch|pallet1-m1|switch|Sector access switch|Siemens|SCALANCE XC208|SIM-00236|Ethernet|192.0.2.87
pallet1-m1-plc|pallet1-m1|controller|Machine controller|Siemens|SIMATIC CPU 1516-3 PN/DP|SIM-00131|PROFINET|192.0.2.50
pallet1-m1-qnx|pallet1-m1|qnx|Logical QNX service|QNX|QNX 8.0 simulated endpoint|SIM-00132|Ethernet|192.0.2.51
pallet1-m1-qnx-can|pallet1-m1-qnx|controller|CAN interface controller|Microchip|MCP2515|SIM-00228|SPI|CS 0
pallet1-m1-qnx-uart|pallet1-m1-qnx|controller|RS-232 transceiver|Texas Instruments|MAX3232|SIM-00229|UART|UART 1
pallet1-m1-hmi|pallet1-m1|hmi|Operator panel|Siemens|TP700 Comfort|SIM-00133|PROFINET|192.0.2.52
pallet1-m1-robot1|pallet1-m1|robot|Palletising robot 1|ABB|IRB 460|SIM-00134|Ethernet|192.0.2.53
pallet1-m1-robot1-enc|pallet1-m1-robot1|sensor|Joint encoder|Lab component|Incremental encoder|SIM-00135|Encoder|axis 1
pallet1-m1-robot1-grip|pallet1-m1-robot1|actuator|Gripper|Lab component|Pneumatic gripper|SIM-00136|Digital IO|DO 1
pallet1-m1-robot2|pallet1-m1|robot|Palletising robot 2|ABB|IRB 460|SIM-00137|Ethernet|192.0.2.54
pallet1-m1-robot2-enc|pallet1-m1-robot2|sensor|Joint encoder|Lab component|Incremental encoder|SIM-00138|Encoder|axis 2
pallet1-m1-robot2-grip|pallet1-m1-robot2|actuator|Gripper|Lab component|Pneumatic gripper|SIM-00139|Digital IO|DO 2
pallet2|shipping|area|Line 2 palletising|-|-|-|-|-
pallet2-m1|pallet2|machine|Palletising cell pallet2|Lab assembly|Robot cell|SIM-00140|-|-
pallet2-m1-plc|pallet2-m1|controller|Machine controller|Siemens|SIMATIC CPU 1516-3 PN/DP|SIM-00141|PROFINET|192.0.2.55
pallet2-m1-hmi|pallet2-m1|hmi|Operator panel|Siemens|TP700 Comfort|SIM-00142|PROFINET|192.0.2.56
pallet2-m1-robot1|pallet2-m1|robot|Palletising robot 1|ABB|IRB 460|SIM-00143|Ethernet|192.0.2.57
pallet2-m1-robot1-enc|pallet2-m1-robot1|sensor|Joint encoder|Lab component|Incremental encoder|SIM-00144|Encoder|axis 1
pallet2-m1-robot1-grip|pallet2-m1-robot1|actuator|Gripper|Lab component|Pneumatic gripper|SIM-00145|Digital IO|DO 1
pallet2-m1-robot2|pallet2-m1|robot|Palletising robot 2|ABB|IRB 460|SIM-00146|Ethernet|192.0.2.58
pallet2-m1-robot2-enc|pallet2-m1-robot2|sensor|Joint encoder|Lab component|Incremental encoder|SIM-00147|Encoder|axis 2
pallet2-m1-robot2-grip|pallet2-m1-robot2|actuator|Gripper|Lab component|Pneumatic gripper|SIM-00148|Digital IO|DO 2
dispatch|shipping|area|Dispatch|-|-|-|-|-
dispatch-m1|dispatch|machine|Conveyor dispatch|Krones|PalCo|SIM-00149|-|-
dispatch-m1-plc|dispatch-m1|controller|Machine controller|Siemens|SIMATIC CPU 1516-3 PN/DP|SIM-00150|PROFINET|192.0.2.59
dispatch-m1-hmi|dispatch-m1|hmi|Operator panel|Siemens|TP700 Comfort|SIM-00151|PROFINET|192.0.2.60
dispatch-m1-presence1|dispatch-m1|sensor|Presence detector 1|SICK|WTB4-3P3214S59|SIM-00152|Digital IO|DI 1
dispatch-m1-presence2|dispatch-m1|sensor|Presence detector 2|SICK|WTB4-3P3214S59|SIM-00153|Digital IO|DI 2
dispatch-m1-presence3|dispatch-m1|sensor|Presence detector 3|SICK|WTB4-3P3214S59|SIM-00154|Digital IO|DI 3
dispatch-m1-drive|dispatch-m1|actuator|Drive controller|Siemens|SINAMICS G120|SIM-00155|PROFINET|192.0.2.61
dispatch-m1-encoder|dispatch-m1|sensor|Speed feedback|Lab component|Incremental encoder|SIM-00156|Encoder|counter 1
utilities|plant|sector|Utilities|-|-|-|-|-
hvac|utilities|area|Ventilation|-|-|-|-|-
hvac-m1|hvac|machine|HVAC unit hvac|Lab assembly|Reference machine|SIM-00157|-|-
hvac-m1-switch|hvac-m1|switch|Sector access switch|Siemens|SCALANCE XC208|SIM-00237|Ethernet|192.0.2.88
hvac-m1-plc|hvac-m1|controller|Machine controller|Siemens|SIMATIC CPU 1516-3 PN/DP|SIM-00158|PROFINET|192.0.2.62
hvac-m1-qnx|hvac-m1|qnx|Logical QNX service|QNX|QNX 8.0 simulated endpoint|SIM-00159|Ethernet|192.0.2.63
hvac-m1-qnx-can|hvac-m1-qnx|controller|CAN interface controller|Microchip|MCP2515|SIM-00230|SPI|CS 0
hvac-m1-qnx-uart|hvac-m1-qnx|controller|RS-232 transceiver|Texas Instruments|MAX3232|SIM-00231|UART|UART 1
hvac-m1-hmi|hvac-m1|hmi|Operator panel|Siemens|TP700 Comfort|SIM-00160|PROFINET|192.0.2.64
hvac-m1-temp1|hvac-m1|sensor|Temperature 1|ifm|TA2405|SIM-00161|IO-Link|port 1
hvac-m1-temp2|hvac-m1|sensor|Temperature 2|ifm|TA2405|SIM-00162|IO-Link|port 2
hvac-m1-temp3|hvac-m1|sensor|Temperature 3|ifm|TA2405|SIM-00163|IO-Link|port 3
hvac-m1-pressure1|hvac-m1|sensor|Pressure 1|Endress+Hauser|Cerabar PMP51B|SIM-00164|4-20 mA|AI 1
hvac-m1-pressure2|hvac-m1|sensor|Pressure 2|Endress+Hauser|Cerabar PMP51B|SIM-00165|4-20 mA|AI 2
hvac-m1-drive|hvac-m1|actuator|Pump/fan drive|Siemens|SINAMICS G120|SIM-00166|PROFINET|192.0.2.65
air|utilities|area|Compressed air|-|-|-|-|-
air-m1|air|machine|Compressor skid air|Atlas Copco|GA 37 VSD+|SIM-00167|-|-
air-m1-plc|air-m1|controller|Machine controller|Siemens|SIMATIC CPU 1516-3 PN/DP|SIM-00168|PROFINET|192.0.2.66
air-m1-hmi|air-m1|hmi|Operator panel|Siemens|TP700 Comfort|SIM-00169|PROFINET|192.0.2.67
air-m1-temp1|air-m1|sensor|Temperature 1|ifm|TA2405|SIM-00170|IO-Link|port 1
air-m1-temp2|air-m1|sensor|Temperature 2|ifm|TA2405|SIM-00171|IO-Link|port 2
air-m1-temp3|air-m1|sensor|Temperature 3|ifm|TA2405|SIM-00172|IO-Link|port 3
air-m1-pressure1|air-m1|sensor|Pressure 1|Endress+Hauser|Cerabar PMP51B|SIM-00173|4-20 mA|AI 1
air-m1-pressure2|air-m1|sensor|Pressure 2|Endress+Hauser|Cerabar PMP51B|SIM-00174|4-20 mA|AI 2
air-m1-drive|air-m1|actuator|Pump/fan drive|Siemens|SINAMICS G120|SIM-00175|PROFINET|192.0.2.68
power|utilities|area|Electrical distribution|-|-|-|-|-
power-m1|power|machine|Power cabinet power|Lab assembly|Reference machine|SIM-00176|-|-
power-m1-plc|power-m1|controller|Machine controller|Siemens|SIMATIC CPU 1516-3 PN/DP|SIM-00177|PROFINET|192.0.2.69
power-m1-hmi|power-m1|hmi|Operator panel|Siemens|TP700 Comfort|SIM-00178|PROFINET|192.0.2.70
power-m1-presence1|power-m1|sensor|Presence detector 1|SICK|WTB4-3P3214S59|SIM-00179|Digital IO|DI 1
power-m1-presence2|power-m1|sensor|Presence detector 2|SICK|WTB4-3P3214S59|SIM-00180|Digital IO|DI 2
power-m1-presence3|power-m1|sensor|Presence detector 3|SICK|WTB4-3P3214S59|SIM-00181|Digital IO|DI 3
power-m1-drive|power-m1|actuator|Drive controller|Siemens|SINAMICS G120|SIM-00182|PROFINET|192.0.2.71
power-m1-encoder|power-m1|sensor|Speed feedback|Lab component|Incremental encoder|SIM-00183|Encoder|counter 1
safety|plant|sector|Fire & safety|-|-|-|-|-
fire|safety|area|Fire detection|-|-|-|-|-
fire-m1|fire|machine|Fire panel fire|Lab assembly|Reference machine|SIM-00184|-|-
fire-m1-switch|fire-m1|switch|Sector access switch|Siemens|SCALANCE XC208|SIM-00238|Ethernet|192.0.2.89
fire-m1-plc|fire-m1|controller|Machine controller|Siemens|SIMATIC CPU 1516-3 PN/DP|SIM-00185|PROFINET|192.0.2.72
fire-m1-hmi|fire-m1|hmi|Operator panel|Siemens|TP700 Comfort|SIM-00186|PROFINET|192.0.2.73
fire-m1-smoke1|fire-m1|sensor|Smoke detector 1|Siemens|OP720|SIM-00187|FDnet|loop 1 / 1
fire-m1-smoke2|fire-m1|sensor|Smoke detector 2|Siemens|OP720|SIM-00188|FDnet|loop 1 / 2
fire-m1-smoke3|fire-m1|sensor|Smoke detector 3|Siemens|OP720|SIM-00189|FDnet|loop 1 / 3
fire-m1-smoke4|fire-m1|sensor|Smoke detector 4|Siemens|OP720|SIM-00190|FDnet|loop 1 / 4
fire-m1-smoke5|fire-m1|sensor|Smoke detector 5|Siemens|OP720|SIM-00191|FDnet|loop 1 / 5
fire-m1-smoke6|fire-m1|sensor|Smoke detector 6|Siemens|OP720|SIM-00192|FDnet|loop 1 / 6
supervision|plant|sector|OT supervision|-|-|-|-|-
ot|supervision|area|OT control room|-|-|-|-|-
ot-m1|ot|machine|Supervision station ot|Lab assembly|Reference machine|SIM-00193|-|-
ot-m1-switch|ot-m1|switch|Sector access switch|Siemens|SCALANCE XC208|SIM-00239|Ethernet|192.0.2.90
ot-m1-plc|ot-m1|controller|Machine controller|Siemens|SIMATIC CPU 1516-3 PN/DP|SIM-00194|PROFINET|192.0.2.74
ot-m1-hmi|ot-m1|hmi|Operator panel|Siemens|TP700 Comfort|SIM-00195|PROFINET|192.0.2.75
ot-m1-presence1|ot-m1|sensor|Presence detector 1|SICK|WTB4-3P3214S59|SIM-00196|Digital IO|DI 1
ot-m1-presence2|ot-m1|sensor|Presence detector 2|SICK|WTB4-3P3214S59|SIM-00197|Digital IO|DI 2
ot-m1-presence3|ot-m1|sensor|Presence detector 3|SICK|WTB4-3P3214S59|SIM-00198|Digital IO|DI 3
ot-m1-drive|ot-m1|actuator|Drive controller|Siemens|SINAMICS G120|SIM-00199|PROFINET|192.0.2.76
ot-m1-encoder|ot-m1|sensor|Speed feedback|Lab component|Incremental encoder|SIM-00200|Encoder|counter 1
maintenance|plant|sector|Maintenance|-|-|-|-|-
workshop|maintenance|area|Maintenance workshop|-|-|-|-|-
workshop-m1|workshop|machine|Test bench workshop|Lab assembly|Reference machine|SIM-00201|-|-
workshop-m1-switch|workshop-m1|switch|Sector access switch|Siemens|SCALANCE XC208|SIM-00240|Ethernet|192.0.2.91
workshop-m1-plc|workshop-m1|controller|Machine controller|Siemens|SIMATIC CPU 1516-3 PN/DP|SIM-00202|PROFINET|192.0.2.77
workshop-m1-hmi|workshop-m1|hmi|Operator panel|Siemens|TP700 Comfort|SIM-00203|PROFINET|192.0.2.78
workshop-m1-presence1|workshop-m1|sensor|Presence detector 1|SICK|WTB4-3P3214S59|SIM-00204|Digital IO|DI 1
workshop-m1-presence2|workshop-m1|sensor|Presence detector 2|SICK|WTB4-3P3214S59|SIM-00205|Digital IO|DI 2
workshop-m1-presence3|workshop-m1|sensor|Presence detector 3|SICK|WTB4-3P3214S59|SIM-00206|Digital IO|DI 3
workshop-m1-drive|workshop-m1|actuator|Drive controller|Siemens|SINAMICS G120|SIM-00207|PROFINET|192.0.2.79
workshop-m1-encoder|workshop-m1|sensor|Speed feedback|Lab component|Incremental encoder|SIM-00208|Encoder|counter 1
quality|plant|sector|Quality|-|-|-|-|-
qualitylab|quality|area|Quality laboratory|-|-|-|-|-
qualitylab-m1|qualitylab|machine|Inspection bench qualitylab|METTLER TOLEDO|C35 WD|SIM-00209|-|-
qualitylab-m1-switch|qualitylab-m1|switch|Sector access switch|Siemens|SCALANCE XC208|SIM-00241|Ethernet|192.0.2.92
qualitylab-m1-plc|qualitylab-m1|controller|Machine controller|Siemens|SIMATIC CPU 1516-3 PN/DP|SIM-00210|PROFINET|192.0.2.80
qualitylab-m1-hmi|qualitylab-m1|hmi|Operator panel|Siemens|TP700 Comfort|SIM-00211|PROFINET|192.0.2.81
qualitylab-m1-presence1|qualitylab-m1|sensor|Presence detector 1|SICK|WTB4-3P3214S59|SIM-00212|Digital IO|DI 1
qualitylab-m1-presence2|qualitylab-m1|sensor|Presence detector 2|SICK|WTB4-3P3214S59|SIM-00213|Digital IO|DI 2
qualitylab-m1-presence3|qualitylab-m1|sensor|Presence detector 3|SICK|WTB4-3P3214S59|SIM-00214|Digital IO|DI 3
qualitylab-m1-drive|qualitylab-m1|actuator|Drive controller|Siemens|SINAMICS G120|SIM-00215|PROFINET|192.0.2.82
qualitylab-m1-encoder|qualitylab-m1|sensor|Speed feedback|Lab component|Incremental encoder|SIM-00216|Encoder|counter 1
MANIFEST
nohup "$LAB/worker" "$LAB" warehouse-m1 20083 20001 20002 20003 </dev/null >"$LAB/warehouse-m1.log" 2>&1 &
nohup "$LAB/worker" "$LAB" tanks-m1 20004 20005 20006 </dev/null >"$LAB/tanks-m1.log" 2>&1 &
nohup "$LAB/worker" "$LAB" water-m1 20084 20007 20008 20009 </dev/null >"$LAB/water-m1.log" 2>&1 &
nohup "$LAB/worker" "$LAB" mix-m1 20010 20011 20012 20013 </dev/null >"$LAB/mix-m1.log" 2>&1 &
nohup "$LAB/worker" "$LAB" heat-m1 20014 20015 20016 </dev/null >"$LAB/heat-m1.log" 2>&1 &
nohup "$LAB/worker" "$LAB" cip-m1 20017 20018 20019 </dev/null >"$LAB/cip-m1.log" 2>&1 &
nohup "$LAB/worker" "$LAB" l1-fill-m1 20085 20020 20021 20022 20023 </dev/null >"$LAB/l1-fill-m1.log" 2>&1 &
nohup "$LAB/worker" "$LAB" l1-conv-m1 20024 20025 20026 </dev/null >"$LAB/l1-conv-m1.log" 2>&1 &
nohup "$LAB/worker" "$LAB" l1-label-m1 20027 20028 20029 </dev/null >"$LAB/l1-label-m1.log" 2>&1 &
nohup "$LAB/worker" "$LAB" l2-fill-m1 20030 20031 20032 20033 </dev/null >"$LAB/l2-fill-m1.log" 2>&1 &
nohup "$LAB/worker" "$LAB" l2-conv-m1 20034 20035 20036 </dev/null >"$LAB/l2-conv-m1.log" 2>&1 &
nohup "$LAB/worker" "$LAB" l2-label-m1 20037 20038 20039 </dev/null >"$LAB/l2-label-m1.log" 2>&1 &
nohup "$LAB/worker" "$LAB" case1-m1 20086 20040 20041 20042 20043 20093 </dev/null >"$LAB/case1-m1.log" 2>&1 &
nohup "$LAB/worker" "$LAB" case2-m1 20044 20045 20046 20094 </dev/null >"$LAB/case2-m1.log" 2>&1 &
nohup "$LAB/worker" "$LAB" inspect-m1 20047 20048 20049 </dev/null >"$LAB/inspect-m1.log" 2>&1 &
nohup "$LAB/worker" "$LAB" pallet1-m1 20087 20050 20051 20052 20053 20054 </dev/null >"$LAB/pallet1-m1.log" 2>&1 &
nohup "$LAB/worker" "$LAB" pallet2-m1 20055 20056 20057 20058 </dev/null >"$LAB/pallet2-m1.log" 2>&1 &
nohup "$LAB/worker" "$LAB" dispatch-m1 20059 20060 20061 </dev/null >"$LAB/dispatch-m1.log" 2>&1 &
nohup "$LAB/worker" "$LAB" hvac-m1 20088 20062 20063 20064 20065 </dev/null >"$LAB/hvac-m1.log" 2>&1 &
nohup "$LAB/worker" "$LAB" air-m1 20066 20067 20068 </dev/null >"$LAB/air-m1.log" 2>&1 &
nohup "$LAB/worker" "$LAB" power-m1 20069 20070 20071 </dev/null >"$LAB/power-m1.log" 2>&1 &
nohup "$LAB/worker" "$LAB" fire-m1 20089 20072 20073 </dev/null >"$LAB/fire-m1.log" 2>&1 &
nohup "$LAB/worker" "$LAB" ot-m1 20090 20074 20075 20076 </dev/null >"$LAB/ot-m1.log" 2>&1 &
nohup "$LAB/worker" "$LAB" workshop-m1 20091 20077 20078 20079 </dev/null >"$LAB/workshop-m1.log" 2>&1 &
nohup "$LAB/worker" "$LAB" qualitylab-m1 20092 20080 20081 20082 </dev/null >"$LAB/qualitylab-m1.log" 2>&1 &
sleep 2
for machine in warehouse-m1 tanks-m1 water-m1 mix-m1 heat-m1 cip-m1 l1-fill-m1 l1-conv-m1 l1-label-m1 l2-fill-m1 l2-conv-m1 l2-label-m1 case1-m1 case2-m1 inspect-m1 pallet1-m1 pallet2-m1 dispatch-m1 hvac-m1 air-m1 power-m1 fire-m1 ot-m1 workshop-m1 qualitylab-m1; do
  test -s "$LAB/$machine.live" || { echo "Worker failed: $machine" >&2; exit 1; }
done
mv "$LAB/manifest.tmp" "$LAB/manifest"
trap - 0
echo "Factory lab: 25 native machine workers; 94 loopback TCP listeners; 281 declared hierarchy/asset records."
echo "Select industrial profile in Studio. Stop with the same script and argument stop."
