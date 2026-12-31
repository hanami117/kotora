-- What sits in the bar: what plays, else what airs next, else only the icon. Nothing while Kotora is closed.
local common = require("./common.luau")

local function tooltip(state)
    local now, next = state.now, state.next
    if now then
        local episode = if now.episode then `Episode {now.episode}` else now.file
        local lines = { now.title, if now.closed then episode else `{episode} in {now.player}` }
        if state.asks then table.insert(lines, `Click the check mark: {common.question(now)}`) end
        return table.concat(lines, "\n")
    end
    return "Kotora" .. (if next then `\n{next.title}, episode {next.progress + 1}: {next.air_slot}`
        elseif state.problem then "\n" .. state.problem else "")
end

-- One click records the episode
local function confirm()
    common.request({ cmd = "confirm" }, function(reply)
        if reply.reply == "error" then noctalia.notifyError("Kotora", reply.message) end
    end)
end

local function show(state)
    state = state or {}
    barWidget.setVisible(state.running == true)
    if not state.running then return end

    local now, next, asks = state.now, state.next, state.asks
    local color = if asks then common.good else nil
    local children = {}
    if asks and not barWidget.isVertical() then
        children[1] = ui.row({ key = "confirm", paddingH = 4, align = "center", tooltip = common.question(now), onClick = confirm }, {
            ui.glyph({ name = "check", size = 18, color = color }),
        })
    elseif now then
        children[1] = ui.glyph({ key = "playing", name = if now.playing then "player-play-filled" else "player-pause-filled", size = 14, color = color })
    else
        children[1] = ui.image({ key = "icon", path = "kotora.svg", width = 18, height = 18 })
    end
    if (now or next) and not barWidget.isVertical() then
        -- The title is cut when long, the end never is
        local rest
        if now then
            local episode = if now.episode then tostring(now.episode) else ""
            rest = if now.recorded then episode .. " ✓"
                elseif asks or now.closed or not now.percent then episode
                elseif episode == "" then `{now.percent}%` else `{episode} · {now.percent}%`
        else
            rest = `{next.progress + 1} · {common.until_(next.air_at, state.clock)}`
        end
        local opacity = if now then 1 else 0.75
        table.insert(children, ui.label({ key = "title", text = (now or next).title, maxWidth = 200, maxLines = 1, color = color, opacity = opacity }))
        table.insert(children, ui.label({ key = "rest", text = rest, color = color, opacity = opacity, visible = rest ~= "" }))
    end
    barWidget.render(ui.row({ gap = 5, paddingH = 4, align = "center" }, children))
    barWidget.setTooltip(tooltip(state))
end

function onClick()
    noctalia.togglePanel("hanami117/kotora:details")
end

function onMiddleClick()
    common.open()
end

noctalia.state.watch("state", show)
show(noctalia.state.get("state"))
