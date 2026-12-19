-- Completion menu: bordered, on the editor background, with columns
-- label | kind icon + kind name | signature (italic, dimmed).
return {
  "saghen/blink.cmp",
  opts = {
    -- Up/Down move through the command-line menu when it is open and browse
    -- history otherwise.
    cmdline = {
      keymap = {
        ["<Down>"] = { "select_next", "fallback" },
        ["<Up>"] = { "select_prev", "fallback" },
      },
    },
    completion = {
      menu = {
        border = "single",
        max_height = 12,
        draw = {
          padding = { 2, 1 },
          gap = 3,
          -- Command-line items are all "Property", so show only their names.
          columns = function(ctx)
            if ctx.mode == "cmdline" then
              return { { "label" } }
            end
            return {
              { "label" },
              { "kind_icon", "kind", gap = 1 },
              { "signature" },
            }
          end,
          components = {
            -- The label alone; its signature moves to its own column.
            label = {
              width = { fill = true, max = 50 },
              text = function(ctx)
                return ctx.label
              end,
              highlight = function(ctx)
                local highlights = {
                  { 0, #ctx.label, group = ctx.deprecated and "BlinkCmpLabelDeprecated" or "BlinkCmpLabel" },
                }
                for _, idx in ipairs(ctx.label_matched_indices) do
                  table.insert(highlights, { idx, idx + 1, group = "BlinkCmpLabelMatch" })
                end
                return highlights
              end,
            },
            -- One colour for icon and kind name instead of a colour per kind.
            kind_icon = {
              highlight = "BlinkCmpKind",
            },
            kind = {
              width = { fill = false },
              highlight = "BlinkCmpKind",
            },
            signature = {
              width = { max = 80 },
              text = function(ctx)
                local detail = ctx.label_detail ~= "" and ctx.label_detail or ctx.item.detail or ""
                return (detail:gsub("\n", " "))
              end,
              highlight = "BlinkCmpLabelDetail",
            },
          },
        },
      },
    },
  },
}
