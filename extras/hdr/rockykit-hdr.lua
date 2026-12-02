-- RockyKit: expose only the active source transfer function on mpv's own window.
local mp = require "mp"
local loaded = false
local current = "sdr"
local suffix = "%%ROCKYKIT_SIGNAL_SUFFIX%%"
local initial = mp.get_property("options/title") or "${media-title}"

local function publish(is_hdr)
    if not suffix:match("^[0-9a-f]+$") then return end
    local pipe = io.open("\\\\.\\pipe\\RockyKit.HdrSignal.v1." .. suffix, "r+b")
    if pipe then
        if pipe:write(is_hdr and "1" or "2") and pipe:flush() then
            -- Keep the sender connected until RockyKit reads and identifies it.
            pipe:read(1)
        end
        pipe:close()
    end
end

local function refresh()
    local gamma = loaded and mp.get_property("video-params/gamma") or nil
    local active = loaded and not mp.get_property_native("eof-reached")
    local next_state = (active and (gamma == "pq" or gamma == "hlg")) and "hdr" or "sdr"
    if next_state ~= current then
        current = next_state
        mp.set_property("options/title",
            (current == "hdr" and "[RockyKit HDR] " or "[RockyKit SDR] ") .. initial)
        publish(current == "hdr")
    end
end

mp.set_property("options/title", "[RockyKit SDR] " .. initial)
publish(false)
mp.register_event("start-file", function() loaded = false; refresh() end)
mp.register_event("file-loaded", function() loaded = true; refresh() end)
mp.register_event("end-file", function() loaded = false; refresh() end)
mp.observe_property("video-params/gamma", "string", refresh)
mp.observe_property("eof-reached", "bool", refresh)
