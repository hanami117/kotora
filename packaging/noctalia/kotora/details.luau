-- The popup: what plays, the Watching list, and the next 7 days.
local common = require("./common.luau")
local SMALL = 12 -- font size

local state, airing = {}, nil
local open, tab = false, 1
local notice -- { text, color, retry, retryUndo, undo }: how the last click went
local render

-- Sends a request and says how it went. `undo` turns a successful reply into the request that takes it back.
local function send(message, undo)
    common.request(message, function(reply)
        local failed = reply.reply == "error"
        local text = reply.message or (reply.entry and `{reply.entry.title} is now at episode {reply.entry.progress}`)
        notice = nil
        if text then
            notice = { text = text, color = if failed and not reply.anyway then common.bad elseif failed then "secondary" else common.good }
            if reply.anyway then
                notice.retry, notice.retryUndo = table.clone(message), undo
                notice.retry.anyway = true
            end
            if undo and not failed then notice.undo = undo(reply) end
        end
        if open then render() end
    end)
end

local function plusOne(anime)
    -- By id: two anime can share a title
    send({ cmd = "plus_one", title = `#{anime.id}` }, function(reply)
        -- Completing an anime changes more than its progress; that is undone in Kotora's window
        return if reply.entry and reply.entry.status == "Watching" then { cmd = "set", title = `#{anime.id}`, progress = anime.progress } else nil
    end)
end

-- The children that are there: a gap in the list would end it
local function some(...)
    local list = {}
    for i = 1, select("#", ...) do
        local child = select(i, ...)
        if child then table.insert(list, child) end
    end
    return list
end

local function small(text, color)
    return ui.label({ text = text, fontSize = SMALL, maxLines = 1, color = color, opacity = if color then 1 else 0.75 })
end

-- A cover from Kotora's own cache, or the title's first letter until Kotora has it
local function cover(item, height)
    local width = math.round(height * 0.7)
    if item.cover then return ui.image({ path = item.cover, width = width, height = height, fit = "cover", radius = 4 }) end
    return ui.column({ width = width, height = height, radius = 4, fill = "primary/0.2", align = "center", justify = "center" }, {
        ui.label({ text = string.match(item.title, utf8.charpattern) or "", fontWeight = "bold", opacity = 0.6 }),
    })
end

-- What plays, and Kotora's question about it

local function time(seconds)
    local h, m, s = seconds // 3600, seconds // 60 % 60, seconds % 60
    return if h > 0 then string.format("%d:%02d:%02d", h, m, s) else string.format("%d:%02d", m, s)
end

local function nowCard(now)
    local parts = {}
    if now.episode then table.insert(parts, `Episode {now.episode}`) end
    table.insert(parts, if now.closed then "Player closed" elseif now.playing then now.player else `{now.player}, paused`)
    if not now.closed and (now.duration or 0) > 0 then table.insert(parts, `{time(now.position or 0)} / {time(now.duration)}`) end
    local note = if state.asks then now.note else nil
    return ui.row({ key = "now", gap = 12, align = "start" }, {
        cover(now, 90),
        ui.column({ gap = 5, flexGrow = 1 }, some(
            ui.label({ text = now.title, fontWeight = "bold", maxLines = 2 }),
            small(table.concat(parts, " · ")),
            now.percent and not now.closed and ui.progress({ progress = now.percent / 100, height = 6 }),
            now.recorded and small(`Episode {now.recorded} recorded`, common.good),
            note and ui.label({ text = note, fontSize = SMALL, maxLines = 3 }),
            state.asks and ui.row({ gap = 6 }, {
                ui.button({ glyph = "check", text = common.question(now), variant = "primary", controlSize = "sm",
                    onClick = function() send({ cmd = "confirm" }) end }),
                ui.button({ text = "Not now", variant = "ghost", controlSize = "sm", onClick = function() send({ cmd = "dismiss" }) end }),
            })
        )),
    })
end

-- One anime of the Watching list: progress, what comes next, play and +1

local function animeRow(a)
    local nextEpisode, total = a.progress + 1, a.episodes or 0
    local finished = total > 0 and a.progress >= total
    local below
    if not finished then
        below = if a.on_disk then small(`Episode {nextEpisode} is ready to play`, common.good)
            elseif a.aired then small(`Episode {nextEpisode} is out`)
            elseif a.air_at then small(`Episode {nextEpisode} on {a.air_slot}, in {common.until_(a.air_at, state.clock)}`) else nil
    end
    return ui.row({ key = tostring(a.id), gap = 10, align = "center" }, some(
        cover(a, 54),
        ui.column({ gap = 3, flexGrow = 1 }, some(
            ui.label({ text = a.title, maxLines = 1 }),
            ui.row({ gap = 8, align = "center" }, some(
                total > 0 and ui.progress({ progress = a.progress / total, height = 6, flexGrow = 1 }),
                small(if total > 0 then `{a.progress} / {total}` else `Episode {a.progress}`)
            )),
            below
        )),
        a.on_disk and ui.button({ glyph = "player-play", variant = "ghost", controlSize = "sm", tooltip = `Play episode {nextEpisode}`,
            onClick = function() send({ cmd = "next", title = `#{a.id}` }) end }),
        ui.button({ text = "+1", variant = "ghost", controlSize = "sm", enabled = not finished, tooltip = `Mark episode {nextEpisode} as watched`,
            onClick = function() plusOne(a) end })
    ))
end

-- One episode of the next 7 days
local function airingRow(item)
    local behind = item.behind or 0
    return ui.row({ key = `{item.title} {item.episode}`, gap = 10, align = "center" }, {
        cover(item, 54),
        ui.column({ gap = 3, flexGrow = 1 }, {
            ui.label({ text = item.title, maxLines = 1 }),
            small(`Episode {item.episode}` .. (if behind > 0 then ` · {behind} episode{if behind == 1 then "" else "s"} to watch first` else "")),
        }),
        ui.column({ gap = 3, align = "end" }, {
            ui.label({ text = `{item.day} {item.time}` }),
            small(`in {common.until_(item.at, state.clock)}`),
        }),
    })
end

local function list(items, draw, empty)
    if not items or #items == 0 then
        local text = state.problem or (if items then empty else "")
        return ui.column({ key = "empty" .. tab, flexGrow = 1, align = "center", justify = "center", padding = 32 }, {
            ui.label({ text = text, opacity = 0.7, maxLines = 3, maxWidth = 340, textAlign = "center" }),
        })
    end
    local children = {}
    for i, item in items do children[i] = draw(item) end
    return ui.scroll({ key = "list" .. tab, flexGrow = 1, gap = 12, paddingV = 4 }, children)
end

-- The whole popup

local function noticeBar()
    local function follow(text, message, undo)
        return message and ui.button({ key = text, text = text, variant = "outline", controlSize = "sm", onClick = function() send(message, undo) end })
    end
    return ui.row({ key = "notice", gap = 8, padding = 8, radius = 6, align = "center",
        fill = notice.color .. "/0.15", border = notice.color, borderWidth = 1 }, some(
        ui.label({ text = notice.text, flexGrow = 1, maxLines = 3, fontSize = 13 }),
        follow("Mark anyway", notice.retry, notice.retryUndo),
        follow("Undo", notice.undo),
        ui.button({ key = "close", glyph = "x", variant = "ghost", controlSize = "sm", tooltip = "Close", onClick = function()
            notice = nil
            render()
        end })
    ))
end

local function footer()
    local queue = state.queue or 0
    local text = if queue > 0 then `{queue} change{if queue == 1 then "" else "s"} waiting to sync` else nil
    if state.offline then
        text = if text then "Offline, " .. text else "Offline"
    elseif not text and state.syncedAt then
        text = "Synced " .. common.ago(state.syncedAt, state.clock)
    end
    return ui.row({ key = "footer", gap = 8, align = "center" }, {
        ui.label({ text = text or "", flexGrow = 1, maxLines = 1, fontSize = 13, opacity = 0.75 }),
        ui.button({ glyph = "refresh", text = "Sync", variant = "ghost", controlSize = "sm",
            enabled = state.loaded == true and not state.offline, onClick = function() send({ cmd = "sync" }) end }),
    })
end

function render()
    panel.render(ui.column({ flexGrow = 1, gap = 10 }, some(
        ui.row({ key = "header", gap = 8, align = "center" }, {
            ui.label({ text = "Kotora", fontSize = 18, flexGrow = 1 }),
            ui.button({ glyph = "app-window", text = "Open", variant = "ghost", controlSize = "sm", onClick = function()
                common.open()
                panel.close()
            end }),
        }),
        notice and noticeBar(),
        state.now and nowCard(state.now),
        ui.segmented({
            key = "tabs", options = { if state.loaded then `Watching ({#state.rows})` else "Watching", "Next 7 days" },
            selectedIndex = tab - 1, enabled = state.loaded == true,
            onChange = function(index)
                tab = tonumber(index) + 1
                render()
            end,
        }),
        if tab == 1 then list(state.rows, animeRow, "Nothing on your Watching list")
            else list(airing, airingRow, "Nothing airs in the next 7 days"),
        footer()
    )))
end

function onOpen()
    open, tab, notice = true, 1, nil
    state, airing = noctalia.state.get("state") or {}, noctalia.state.get("airing")
    noctalia.state.set("open", true)
    render()
end

function onClose()
    open = false
    noctalia.state.set("open", false)
end

noctalia.state.watch("state", function(new)
    state = new or {}
    if open then
        if state.running then render() else panel.close() end
    end
end)
noctalia.state.watch("airing", function(new)
    airing = new
    if open then render() end
end)
