# Rg-fancy

Rg-fancy is a Neovim plugin to use [ripgrep](https://github.com/BurntSushi/ripgrep) with a special UI.


# Requirements

- Neovim 0.13
- Rust (stable) with Cargo

No ripgrep binary is required. Rg-fancy uses the [grep-searcher](https://crates.io/crates/grep-searcher) crate directly.


# Install

Once all namespaces in `opts.ns` have registered, `nvim-router.nvim` runs `cargo build --profile nvim-router` and starts the RPC process.

The first build may take a long time.

## Lazy.nvim

### Config

```lua
return {
    -- Dependencies
    { "naughie/my-ui.nvim", lazy = true, opts = {} },

    {
        "naughie/nvim-router.nvim",
        lazy = false,
        opts = function(plugin)
            return {
                plugin_dir = plugin.dir,
                ns = { "my-ui", "rg-fancy" },
            }
        end,
    },

    {
        "naughie/rg-fancy.nvim",
        lazy = false,
        opts = function(plugin)
            return {
                plugin_dir = plugin.dir,
                rpc_ns = "rg-fancy",

                -- Lines before and after each match (1 to 10, default 2).
                context_length = 2,

                border = {
                    -- Highlight group for the border of floating windows.
                    -- Defaults to FloatBorder
                    hl_group = "FloatBorder",
                },
                -- Override highlight groups.
                -- You see all of the available highlights and their default values in the ./lua/rg-fancy/highlight.lua.
                hl = {
                    input_hint = { link = "Label" },
                    path = { link = "Operator" },
                    matched = { link = "Visual" },
                    header = { link = "Normal" },
                },

                -- { {mode}, {lhs}, {rhs}, {opts} } (see :h vim.keymap.set())
                -- We accept keys of require('rg-fancy').fn as {rhs}.
                keymaps = {
                    global = {
                        -- Open a grep-result window.
                        { 'n', '<C-g>', 'open_results' },
                    },

                    -- Keymaps on a grep-result window, opened by open_results
                    results = {
                        -- Close the window.
                        { 'n', 'q', 'close_results' },

                        -- Open a grep-input window and enter the insert mode.
                        { 'n', 'i', 'open_and_ins_input' },

                        -- Move to the grep-input window if it already exists.
                        { 'n', '<C-j>', 'focus_input' },

                        -- Open the file at the selected match.
                        { 'n', '<CR>', 'open_item_current' },

                        -- Go to the next/previous grep result.
                        { 'n', 'j', 'goto_next_item_line' },
                        { 'n', 'k', 'goto_prev_item_line' },

                        -- Go to the first/last grep result.
                        { 'n', 'gg', 'goto_first_item_line' },
                        { 'n', 'G', 'goto_last_item_line' },
                    },

                    -- Keymaps on a grep-input window, opened by open_input or open_and_ins_input
                    input = {
                        -- Close the window.
                        { 'n', 'q', 'close_input' },

                        -- Move to the grep-result window.
                        { 'n', '<C-k>', 'focus_results' },

                        -- Clear the buffer content.
                        { 'n', 'd', 'clear_input' },

                        -- Start the search and return to the results window.
                        { 'n', '<CR>', 'grep' },
                    },
                },
            }
        end,
    },
}
```

