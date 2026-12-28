local M = {}

local api = vim.api

local default_hl = {
    input_hint = { link = "Comment" },
    input_hint_notice = { link = "Comment" },
    path = { link = "Directory" },
    line_idx = { link = "LineNr" },
    cursor_line_idx = { link = "CursorLineNr" },
    focus_line_idx = { link = "Special" },
    count = { link = "Comment" },
    context = { link = "Comment" },
    matched = { link = "Search" },
    error = { link = "Error" },
    separator = { link = "FloatBorder" },
    header = { link = "Normal" },
    empty = { link = "Comment" },
}

local hl_names = {
    input_hint = "RgFancyInputHint",
    input_hint_notice = "RgFancyInputHintNotice",
    path = "RgFancyPath",
    line_idx = "RgFancyLineNr",
    cursor_line_idx = "RgFancyCursorLineNr",
    focus_line_idx = "RgFancyFocusLineNr",
    count = "RgFancyCount",
    context = "RgFancyContext",
    matched = "RgFancyMatched",
    error = "RgFancyError",
    separator = "RgFancySeparator",
    header = "RgFancyHeader",
    empty = "RgFancyEmpty",
}
M.hl_groups = hl_names
M.hl_groups.matched_tick = "RgFancyMatchedTick"

function M.set_highlight_groups(opts)
    for key, hl in pairs(hl_names) do
        if opts and opts[key] then
            api.nvim_set_hl(0, hl, opts[key])
        elseif default_hl[key] then
            api.nvim_set_hl(0, hl, default_hl[key])
        end
    end
end

return M
