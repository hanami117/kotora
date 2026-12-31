-- Keeps Kotora's dashboard for the bar and the popup. Kotora signals each change; only the position of what plays is
-- asked for, every ten seconds.
local common = require("./common.luau")
local PLAYING, IDLE = 10000, 60000 -- milliseconds between updates

local state = { running = false }
local open = false             -- the popup, which also shows the next 7 days
local listening = false
local asking, again = false, false
local interval

local function publish(new)
    state = new
    state.clock = os.time()    -- what the countdowns count from
    noctalia.state.set("state", state)
    local wanted = if state.now and state.now.playing then PLAYING else IDLE
    if wanted ~= interval then
        interval = wanted
        noctalia.setUpdateInterval(wanted)
    end
end

-- Kotora asks whether to record what plays, or what just played
local function asks(now)
    return not now.recorded and not now.dismissed and ((now.reached and (now.offer or 0) > 0) or (now.add or "") ~= "")
end

-- The order of `kot`'s dashboard: ready to play, then the soonest to air, then the rest; the last changed first within each
local function sort(rows)
    local function rank(r) return if r.on_disk then 0 elseif r.air_at then 1 else 2 end
    table.sort(rows, function(a, b)
        if rank(a) ~= rank(b) then return rank(a) < rank(b) end
        if rank(a) == 1 and a.air_at ~= b.air_at then return a.air_at < b.air_at end
        if a.updated_at ~= b.updated_at then return a.updated_at > b.updated_at end
        if a.title ~= b.title then return a.title < b.title end
        return (a.id or 0) < (b.id or 0)
    end)
    return rows
end

local function dashboard(reply)
    local new = { running = true, loaded = true, rows = sort(reply.rows), queue = reply.queue, offline = reply.offline, syncedAt = reply.synced_at }
    -- Kotora keeps what was recorded after the player closed, for its own Undo
    local now = reply.now
    if now and (not now.closed or asks(now)) then new.now, new.asks = now, asks(now) end
    for _, r in new.rows do
        if (r.air_at or 0) > os.time() and (not new.next or r.air_at < new.next.air_at) then new.next = r end
    end
    return new
end

local function refresh()
    if not state.running then return end
    if asking then
        again = true
        return
    end
    asking, again = true, false
    common.request({ cmd = "dash" }, function(reply)
        asking = false
        if not state.running then return end
        publish(if reply.reply == "dash" then dashboard(reply) else { running = true, problem = reply.message })
        if again then refresh() end
    end)
    if open then
        common.request({ cmd = "airing" }, function(reply)
            noctalia.state.set("airing", reply.items or {})
        end)
    end
end

local function listen()
    listening = noctalia.runStream(`LC_ALL=C gdbus monitor --session --dest {common.SERVICE} --object-path {common.PATH}; echo ended`, function(line)
        if line == "ended" then
            listening = false
            publish({ running = false })
        elseif string.find(line, "does not have an owner", 1, true) then
            publish({ running = false })
        elseif string.find(line, "is owned by", 1, true) then
            state.running = true
            refresh()
        elseif string.find(line, common.INTERFACE .. ".Changed", 1, true) then
            refresh()
        end
    end)
end

function update()
    if not listening then listen() end
    if not state.running then return end
    local aired = false
    for _, r in state.rows or {} do
        if r.air_at and r.air_at <= os.time() then aired = true end
    end
    if aired or (state.now and state.now.playing) then
        refresh()
    else
        publish(state)
    end
end

noctalia.state.watch("open", function(new)
    open = new
    if open then refresh() end
end)

publish({ running = false })
listen()
