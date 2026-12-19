-- <leader>e / <leader>E: open the explorer, focus it when it is open but
-- another window has focus, and close it only when it already has focus.
local function explorer(opts)
  local picker = Snacks.picker.get({ source = "explorer" })[1]
  if not picker then
    Snacks.explorer(opts)
  elseif picker:is_focused() then
    picker:close()
  else
    picker:focus()
  end
end

return {
  "folke/snacks.nvim",
  keys = {
    {
      "<leader>fe",
      function()
        explorer({ cwd = LazyVim.root() })
      end,
      desc = "Explorer Snacks (root dir)",
    },
    {
      "<leader>fE",
      function()
        explorer()
      end,
      desc = "Explorer Snacks (cwd)",
    },
  },
}
