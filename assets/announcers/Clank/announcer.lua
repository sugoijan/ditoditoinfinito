-- The built-in announcer's script (plan `announcers`, "A pack's
-- script"): run once as its sounds are chosen, it builds its pool of
-- takes. Every sound of its voices is a take of its folder's line in its
-- folder's language (what the folders say by themselves); its languages
-- are offered alone or mixed. The lines still being tried out (round
-- S6c: for now spot ahead) are taken only with Extra lines on.
local extra = { ["gameplay spot ahead"] = true }
local pack = Announcer.pack()
local on = Announcer.param("ExtraLines")
for _, file in ipairs(Announcer.files()) do
  local folder = file:match("^[^/]+/([^/]+)/")
  if on or not extra[folder] then
    pack:take(file)
  end
end
pack:languages({ "en", "ja" }, { mixed = true })
return pack
