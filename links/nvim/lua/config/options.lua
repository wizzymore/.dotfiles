-- Options are automatically loaded before lazy.nvim startup
-- Default options that are always set: https://github.com/LazyVim/LazyVim/blob/main/lua/lazyvim/config/options.lua
-- Add any additional options here
vim.o.tabstop = 2 -- A TAB character looks like 4 spaces
vim.o.softtabstop = 2 -- Number of spaces inserted instead of a TAB character
vim.o.shiftwidth = 2 -- Number of spaces inserted when indenting
-- noice hides the command line (cmdheight 0) only once it loads, after the
-- explorer opened by `nvim .` has sized itself, which left an empty grey row
-- under the explorer. Start with it hidden.
vim.o.cmdheight = 0
