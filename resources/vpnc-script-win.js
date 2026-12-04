var accumulatedExitCode = 0;
var ws = WScript.CreateObject("WScript.Shell");
var env = ws.Environment("Process");
var comspec = ws.ExpandEnvironmentStrings("%comspec%");

var ERROR = 0, INFO = 1, DEBUG = 2, TRACE = 3;
var logLevel = parseInt(env("LOG_LEVEL")) || INFO;
var logTimestamps = false;
var REDIRECT_GATEWAY_METHOD = 0;

function ocTimestamp(d) {
    function pad(number) {
        if (number < 10)
            return '0' + number;
        return number;
    }
    return (d.getFullYear() + '-' + pad(d.getMonth() + 1) + '-' + pad(d.getDate()) + ' '
            + pad(d.getHours()) + ':' + pad(d.getMinutes()) + ':' + pad(d.getSeconds()));
}

function echo(level, msg) {
    var msg_write;
    if (logLevel < level)
        return;

    if (logTimestamps)
        msg_write = "[" + ocTimestamp(new Date()) + "] " + msg;
    else
        msg_write = msg;

    if (env("LOG2FILE")) {
        log.WriteLine(msg_write);
    } else {
        WScript.echo(msg_write);
    }
}

function run_silent(cmd) {
    var fullCmd = comspec + " /C \"" + cmd + "\" > NUL 2>&1";
    var oExec = ws.Exec(fullCmd);
    oExec.StdIn.Close();
}

function run(cmd) {
    var fullCmd = comspec + " /C \"" + cmd + "\" 2>&1";
    echo(DEBUG, "-> " + fullCmd);
    var oExec = ws.Exec(fullCmd);
    oExec.StdIn.Close();

    var s = oExec.StdOut.ReadAll();

    var exitCode = oExec.ExitCode;
    if (exitCode != 0)
        echo(ERROR, "\"" + cmd + "\" returned non-zero exit status: " + exitCode);
    echo((exitCode != 0 ? ERROR : TRACE), "   stdout+stderr dump: " + s);
    accumulatedExitCode += exitCode;

    return s;
}

function run_ignore_err(cmd) {
    var fullCmd = comspec + " /C \"" + cmd + "\" 2>&1";
    var oExec = ws.Exec(fullCmd);
    oExec.StdIn.Close();
    return oExec.StdOut.ReadAll();
}

function getDefaultGateway4Info() {
    var tunIdx = env("TUNIDX");
    var out = run_ignore_err("netsh interface ipv4 show route");
    var lines = out.split(/\r?\n/);
    for (var i = 0; i < lines.length; i++) {
        var m = lines[i].match(/0\.0\.0\.0\/0\s+(\d+)\s+([0-9]+\.[0-9]+\.[0-9]+\.[0-9]+)/);
        if (m && m[1] != tunIdx && m[2] != "0.0.0.0") {
            return { ifIdx: m[1], gw: m[2] };
        }
    }
    var rp = run_ignore_err("route print -4");
    if (rp.match(/0\.0\.0\.0 *(0|128)\.0\.0\.0 *([0-9\.]+)/)) {
        return { ifIdx: "", gw: RegExp.$2 };
    }
    return { ifIdx: "", gw: "" };
}

function getDefaultGateway6() {
    if (run_ignore_err("netsh interface ipv6 show route").match(/::\/0 *([0-9]+ *[0-9a-f:]+)/)) {
        return (RegExp.$1);
    }
    return ("");
}

if (!String.prototype.trim) {
    String.prototype.trim = function () {
        return this.replace(/^[\s\uFEFF\xA0]+|[\s\uFEFF\xA0]+$/g, '');
    };
}

run_silent("chcp 65001");

if (env("LOG2FILE")) {
    var fs = WScript.CreateObject("Scripting.FileSystemObject");
    var tmpdir = fs.GetSpecialFolder(2) + "\\";
    var log = fs.OpenTextFile(tmpdir + "vpnc.log", 8, true);
}

switch (env("reason")) {
case "pre-init":
    break;
case "connect":
    if (env("CISCO_BANNER")) {
        echo(INFO, "--------------------- BANNER ---------------------");
        echo(INFO, env("CISCO_BANNER"));
        echo(INFO, "------------------- BANNER end -------------------");
    }

    var gw4Info = getDefaultGateway4Info();
    var gw4 = gw4Info.gw;
    var gw4If = gw4Info.ifIdx;
    var gw6 = getDefaultGateway6();

    var internal_ip4_netmask = env("INTERNAL_IP4_NETMASK") || "255.255.255.255";
    var internal_gw = env("INTERNAL_IP4_ADDRESS");

    echo(INFO, "Legacy IP Internet gateway: " + gw4 + (gw4If ? (" (if " + gw4If + ")") : ""));
    echo(INFO, "IPv6 Internet gateway     : " + gw6);
    echo(INFO, "VPN Interface Identifiers : \"" + env("TUNDEV") + "\" / " + env("TUNIDX"));
    echo(INFO, "Public VPN Gateway Address: " + env("VPNGATEWAY"));
    echo(INFO, "Internal Legacy IP Address: " + env("INTERNAL_IP4_ADDRESS"));
    echo(INFO, "Internal Legacy IP Netmask: " + internal_ip4_netmask);

    if (env("INTERNAL_IP4_MTU")) {
        echo(INFO, "MTU: " + env("INTERNAL_IP4_MTU"));
        run("netsh interface ipv4 set subinterface " + env("TUNIDX") +
            " mtu=" + env("INTERNAL_IP4_MTU") + " store=active");

        if (env("INTERNAL_IP6_ADDRESS")) {
            run("netsh interface ipv6 set subinterface " + env("TUNIDX") +
                " mtu=" + env("INTERNAL_IP4_MTU") + " store=active");
        }
    }

    var vpngw = env("VPNGATEWAY");
    if (vpngw.match(/:/g)) {
        echo(INFO, "Configuring explicit route to IPv6 VPN gateway " + vpngw);
        run("netsh interface ipv6 add route " + vpngw + "/128 " + gw6);
    } else if (gw4) {
        echo(INFO, "Configuring explicit route to IPv4 VPN gateway " + vpngw);
        run_ignore_err("route delete " + vpngw + " mask 255.255.255.255");
        if (gw4If) {
            run_ignore_err("route delete " + gw4 + " mask 255.255.255.255");
            run("netsh interface ipv4 add route " + gw4 + "/32 " + gw4If + " 0.0.0.0 metric=1 store=active");
            run("netsh interface ipv4 add route " + vpngw + "/32 " + gw4If + " " + gw4 + " metric=1 store=active");
        } else {
            run("route add " + vpngw + " mask 255.255.255.255 " + gw4);
        }
    }
    echo(INFO, "done.");

    echo(INFO, "Configuring \"" + env("TUNDEV") + "\" / " + env("TUNIDX") + " interface for Legacy IP...");

    if (!env("CISCO_SPLIT_INC") && REDIRECT_GATEWAY_METHOD != 2) {
        run("netsh interface ip set interface " + env("TUNIDX") + " metric=1 store=active");
    } else if (env("INTERNAL_IP4_DNS")) {
        run("netsh interface ip set interface " + env("TUNIDX") + " metric=5 store=active");
    }

    if (env("CISCO_SPLIT_INC") || REDIRECT_GATEWAY_METHOD > 0) {
        run("netsh interface ip set address " + env("TUNIDX") + " static " +
            env("INTERNAL_IP4_ADDRESS") + " " + internal_ip4_netmask + " store=active");
    } else {
        run("netsh interface ip set address " + env("TUNIDX") + " static " +
            env("INTERNAL_IP4_ADDRESS") + " " + internal_ip4_netmask + " " + internal_gw +
            " gwmetric=1 store=active");
    }

    run("netsh interface ipv4 delete winsservers " + env("TUNIDX") + " all");
    if (env("INTERNAL_IP4_NBNS")) {
        var wins = env("INTERNAL_IP4_NBNS").split(/ /);
        for (var i = 0; i < wins.length; i++) {
            run("netsh interface ipv4 add winsservers " + env("TUNIDX") + " " + wins[i]);
        }
        echo(INFO, "Configured " + wins.length + " WINS servers: " + wins.join(" "));
    }

    run("netsh interface ipv4 delete dnsservers " + env("TUNIDX") + " all");
    run("netsh interface ipv6 delete dnsservers " + env("TUNIDX") + " all");
    if (env("INTERNAL_IP4_DNS")) {
        var dns = env("INTERNAL_IP4_DNS").split(/ /);
        for (var i = 0; i < dns.length; i++) {
            var protocol = dns[i].indexOf(":") !== -1 ? "ipv6" : "ipv4";
            run("netsh interface " + protocol + " add dnsservers " + env("TUNIDX") + " " + dns[i]
                + " validate=no");
        }
        echo(INFO, "Configured " + dns.length + " DNS servers: " + dns.join(" "));
    }
    echo(INFO, "done.");

    echo(INFO, "Configuring Legacy IP networks:");
    if (env("CISCO_SPLIT_INC")) {
        for (var i = 0; i < parseInt(env("CISCO_SPLIT_INC")); i++) {
            var network = env("CISCO_SPLIT_INC_" + i + "_ADDR");
            var netmask = env("CISCO_SPLIT_INC_" + i + "_MASK");
            var netmasklen = env("CISCO_SPLIT_INC_" + i + "_MASKLEN");
            run("route add " + network + " mask " + netmask +
                " " + internal_gw + " if " + env("TUNIDX"));
            echo(INFO, "Configured Legacy IP split-include route: " + network + "/" + netmasklen);
        }
    } else if (REDIRECT_GATEWAY_METHOD == 1) {
        run("route add 0.0.0.0 mask 0.0.0.0 " + internal_gw + " metric 1");
        echo(INFO, "Configured Legacy IP default route.");
    } else if (REDIRECT_GATEWAY_METHOD == 2) {
        run("route add 0.0.0.0 mask 128.0.0.0 " + internal_gw);
        run("route add 128.0.0.0 mask 128.0.0.0 " + internal_gw);
        echo(INFO, "Configured Legacy IP default route pair (0.0.0.0/1, 128.0.0.0/1)");
    }

    if (env("CISCO_SPLIT_EXC")) {
        for (var i = 0; i < parseInt(env("CISCO_SPLIT_EXC")); i++) {
            var network = env("CISCO_SPLIT_EXC_" + i + "_ADDR");
            var netmask = env("CISCO_SPLIT_EXC_" + i + "_MASK");
            var netmasklen = env("CISCO_SPLIT_EXC_" + i + "_MASKLEN");
            if (gw4If) {
                run("route add " + network + " mask " + netmask + " " + gw4 + " if " + gw4If);
            } else {
                run("route add " + network + " mask " + netmask + " " + gw4);
            }
            echo(INFO, "Configured Legacy IP split-exclude route: " + network + "/" + netmasklen);
        }
    }
    echo(INFO, "Legacy IP route configuration done.");

    if (env("INTERNAL_IP6_ADDRESS")) {
        echo(INFO, "Configuring \"" + env("TUNDEV") + "\" / " + env("TUNIDX") + " interface for IPv6...");

        run("netsh interface ipv6 set address " + env("TUNIDX") + " " + env("INTERNAL_IP6_ADDRESS") + " store=active");

        echo(INFO, "done.");

        echo(INFO, "Configuring IPv6 networks:");
        if (env("INTERNAL_IP6_NETMASK") && !env("INTERNAL_IP6_NETMASK").match("/128$")) {
            run("netsh interface ipv6 add route " + env("INTERNAL_IP6_NETMASK") +
                " " + env("TUNIDX") + " store=active");
        }

        if (env("CISCO_IPV6_SPLIT_INC")) {
            for (var i = 0; i < parseInt(env("CISCO_IPV6_SPLIT_INC")); i++) {
                var network = env("CISCO_IPV6_SPLIT_INC_" + i + "_ADDR");
                var netmasklen = env("CISCO_IPV6_SPLIT_INC_" + i + "_MASKLEN");
                run("netsh interface ipv6 add route " + network + "/" +
                    netmasklen + " " + env("TUNIDX") + " store=active");
                echo(INFO, "Configured IPv6 split-include route: " + network + "/" + netmasklen);
            }
        } else {
            echo(INFO, "Setting default IPv6 route through VPN.");
            run("netsh interface ipv6 add route 2000::/3 " + env("TUNIDX") + " fe80::8 store=active");
        }

        echo(INFO, "IPv6 route configuration done.");
    }

    run_silent("ipconfig /flushdns");
    break;
case "disconnect":
    echo(INFO, "Deconfiguring \"" + env("TUNDEV") + "\" / " + env("TUNIDX") + " interface...");

    var gw4Disc = getDefaultGateway4Info();
    var vpngw = env("VPNGATEWAY");
    if (vpngw.match(/:/g)) {
        echo(INFO, "Removing explicit route to IPv6 VPN gateway " + vpngw);
        run_ignore_err("netsh interface ipv6 delete route " + vpngw + "/128 " + getDefaultGateway6());
    } else {
        echo(INFO, "Removing explicit route to IPv4 VPN gateway " + vpngw);
        run_ignore_err("route delete " + vpngw + " mask 255.255.255.255");
        if (gw4Disc.gw) {
            run_ignore_err("route delete " + gw4Disc.gw + " mask 255.255.255.255");
        }
    }

    echo(INFO, "Removing" + (env("INTERNAL_IP6_ADDRESS") ? " IPv6 and" : "") + " Legacy IP addresses");
    run_ignore_err("netsh interface ipv4 delete address " + env("TUNIDX") + " " +
        env("INTERNAL_IP4_ADDRESS") + " gateway=all");
    run_ignore_err("netsh interface ipv4 delete dnsservers " + env("TUNIDX") + " all");
    run_ignore_err("netsh interface ipv6 delete dnsservers " + env("TUNIDX") + " all");
    if (env("INTERNAL_IP6_ADDRESS")) {
        run_ignore_err("netsh interface ipv6 delete address " + env("TUNIDX") + " " + env("INTERNAL_IP6_ADDRESS") + " store=active");

        if (!env("CISCO_IPV6_SPLIT_INC")) {
            echo(INFO, "Removing default IPv6 route through VPN.");
            run_ignore_err("netsh interface ipv6 delete route 2000::/3 " + env("TUNIDX"));
        }
    }

    if (env("CISCO_SPLIT_EXC")) {
        echo(INFO, "Removing Legacy IP split-exclude routes");
        for (var i = 0; i < parseInt(env("CISCO_SPLIT_EXC")); i++) {
            var network = env("CISCO_SPLIT_EXC_" + i + "_ADDR");
            var netmask = env("CISCO_SPLIT_EXC_" + i + "_MASK");
            run_ignore_err("route delete " + network + " mask " + netmask);
        }
    }

    run_silent("ipconfig /flushdns");
    echo(INFO, "done.");
}

if (env("LOG2FILE")) {
    log.Close();
}

WScript.Quit(accumulatedExitCode);
