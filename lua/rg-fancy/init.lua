local api = vim.api
local router = require("nvim-router")
local ui = require("my-ui")

local M = { fn = {} }
local rpc

for _, method in ipairs({
    "open_results",
    "close_results",
    "focus_results",
    "open_input",
    "close_input",
    "focus_input",
    "clear_input",
    "open_and_ins_input",
    "grep",
    "open_item_current",
    "goto_prev_item_line",
    "goto_next_item_line",
    "goto_first_item_line",
    "goto_last_item_line",
    "next_field",
}) do
    M.fn[method] = function() rpc.notify(method, api.nvim_get_current_tabpage()) end
end

local function on_buffer(role, buf)
    if role == "input" then
        vim.keymap.set("i", "<CR>", M.fn.next_field, { buffer = buf, silent = true })
    else
        api.nvim_create_autocmd("BufWipeout", {
            buffer = buf,
            callback = function() rpc.notify("wipeout", buf) end,
        })
    end
end

local bind_buffer
bind_buffer, M.setup_buf = ui.buffer_bindings(M.fn, on_buffer)

function M.define_keymaps(keymaps)
    if not keymaps then return end

    for _, args in ipairs(keymaps.global or {}) do
        local opts = vim.tbl_extend("force", { silent = true }, args[4] or {})
        vim.keymap.set(args[1], args[2], M.fn[args[3]] or args[3], opts)
    end

    bind_buffer("results", keymaps.results)
    bind_buffer("input", keymaps.input)
end

function M.setup(opts)
    opts = opts or {}
    local dir = opts.plugin_dir or vim.fn.fnamemodify(debug.getinfo(1, "S").source:sub(2), ":p:h:h:h")

    local client, err = router.register({
        path = dir .. "/rust",
        handlers = { { ns = opts.rpc_ns or "rg-fancy", handler = "Handler" } },
        on_start = function()
            local n = type(opts.context_length) == "number" and math.floor(opts.context_length) or 2
            rpc.notify("border", ui.border(opts.border))
            rpc.notify("configure", n, opts.open_input_if_empty ~= false)
        end,
    })
    if not client then
        vim.notify("rg-fancy: " .. err, vim.log.levels.ERROR)
        return nil, err
    end

    rpc = client
    require("rg-fancy.highlight").set_highlight_groups(opts.hl)
    M.define_keymaps(opts.keymaps)

    local group = api.nvim_create_augroup("Naughie_rg-fancy", { clear = true })
    api.nvim_create_autocmd("TabClosed", {
        group = group,
        callback = function() rpc.notify("tabs", api.nvim_list_tabpages()) end,
    })
end

return M
