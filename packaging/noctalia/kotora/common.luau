-- The running Kotora, over D-Bus (`app/src/bus.rs`): one method takes the requests `kot` sends, as JSON.
-- And what the bar and the popup share.
local M = {
    SERVICE = "io.github.hanami117.kotora", PATH = "/io/github/hanami117/kotora", INTERFACE = "io.github.hanami117.kotora.Control",
    good = "tertiary", bad = "error",
}

-- `onReply` gets the reply (`kotora_ctl::Reply`) as a table; a failed call comes as an error reply too
function M.request(message, onReply)
    noctalia.runAsync({ "busctl", "--user", "--auto-start=no", "--timeout=50", "--json=short", "call",
        M.SERVICE, M.PATH, M.INTERFACE, "Request", "s", noctalia.json.encode(message) }, function(result)
        local call = if result.exitCode == 0 then noctalia.json.decode(result.stdout) else nil
        local reply = call and noctalia.json.decode(call.data[1])
        if onReply then onReply(reply or { reply = "error", message = "Kotora did not answer" }) end
    end, 60000)
end

-- Kotora's window. Niri doesn't raise a window that asks for it by itself, so Niri is asked too.
function M.open()
    M.request({ cmd = "show" }, function()
        noctalia.runAsync({ "niri", "msg", "--json", "windows" }, function(result)
            for _, window in (result.exitCode == 0 and noctalia.json.decode(result.stdout)) or {} do
                if window.app_id == M.SERVICE then
                    noctalia.runAsync({ "niri", "msg", "action", "focus-window", "--id", string.format("%d", window.id) })
                end
            end
        end)
    end)
end

-- "2d", "5h", "40m", as `kot` writes them
function M.until_(at, clock)
    local minutes = math.max(0, at - clock) // 60
    if minutes < 1 then return "now" end
    if minutes < 60 then return `{minutes}m` end
    return if minutes < 2880 then `{minutes // 60}h` else `{minutes // 1440}d`
end

function M.ago(at, clock)
    local minutes = math.max(0, clock - at) // 60
    if minutes < 1 then return "just now" end
    if minutes < 60 then return `{minutes} min ago` end
    return if minutes < 2880 then `{minutes // 60} h ago` else `{minutes // 1440} d ago`
end

-- What the check mark does
function M.question(now)
    return now.add or `Update to episode {now.offer}`
end

return M
