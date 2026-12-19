-- lualine's gruvbox theme fills the whole bar with a grey band and dim text.
-- Keep its mode colours, but let the middle of the bar use the editor
-- background and use bright text, so the bar reads like part of the editor.
return {
  "nvim-lualine/lualine.nvim",
  opts = function(_, opts)
    local theme = vim.deepcopy(require("lualine.themes.gruvbox_dark"))
    for name, mode in pairs(theme) do
      if name ~= "inactive" then
        mode.b = { bg = "#3c3836", fg = "#ebdbb2" }
        mode.c = { bg = "NONE", fg = "#d5c4a1" }
      end
    end
    opts.options = opts.options or {}
    opts.options.theme = theme
  end,
}
