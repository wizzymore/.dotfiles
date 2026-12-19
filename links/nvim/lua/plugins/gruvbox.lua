return {
  -- Gruvbox theme
  {
    "ellisonleao/gruvbox.nvim",
    name = "gruvbox",
    priority = 1000,
    config = true,
    opts = {
      contrast = "dark",
      -- Completion menu on the editor background with a thin border and a
      -- subtle selection bar, instead of gruvbox's grey popup.
      overrides = {
        BlinkCmpMenu = { link = "Normal" },
        BlinkCmpMenuBorder = { fg = "#665c54" },
        BlinkCmpMenuSelection = { bg = "#3c3836" },
        BlinkCmpLabel = { fg = "#d5c4a1" },
        BlinkCmpLabelMatch = { fg = "#ebdbb2", bold = true },
        BlinkCmpLabelDetail = { fg = "#928374", italic = true },
        BlinkCmpKind = { fg = "#a89984" },
        BlinkCmpDoc = { link = "Normal" },
        BlinkCmpDocBorder = { fg = "#665c54" },
        -- Let the empty middle of the status bar use the editor background
        -- (see lualine.lua).
        StatusLine = { bg = "NONE" },
      },
    },
  },
  {
    "LazyVim/LazyVim",
    opts = {
      colorscheme = "gruvbox",
    },
  },
}
