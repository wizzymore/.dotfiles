-- Monitor wiki https://wiki.hypr.land/Configuring/Basics/Monitors/
-- Example: output can be found with hyprctl monitors. Edit variables.lua for the monitor outputs instead of here directly
-- hl.monitor({
--     output    = MONITOR1,
--     mode      = "1920x1080@60",
--     position  = "0x0",
--     scale     = "1",
-- })

hl.monitor({
	output = MONITOR1,
	mode = "3840x2160@240",
	position = "auto",
	scale = 1.5, -- 2560x1440 logical, same as KDE
	bitdepth = 10, -- 10-bit output, needed for HDR
	cm = "hdr", -- HDR always on for the desktop
	-- Tune if SDR apps look too dim/washed out in HDR (1.0 = default):
	sdr_eotf = "gamma22", -- gamma 2.2 instead of piecewise sRGB: less washed out
	sdrbrightness = 1.0,
	sdrsaturation = 1.2,
})

local gdk_scale = 1.5
hl.env("GDK_SCALE", tostring(gdk_scale))
