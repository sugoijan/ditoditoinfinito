## Round TW1b: a person's Twitch access (Options → Data and privacy).

# Options → Data and privacy's row: Twitch access a room's features use (about 16
# letters).
twitch-access = Twitch access
# The row's note when the person is signed out.
twitch-none = Nothing connected
# Round DW: the row's note for a person signed in who allowed nothing
# yet (neither bans nor chat).
# Variables:
#   $login (String) - their Twitch account
twitch-signed-in = Signed in as { $login }
# The row's description then: the sign-in alone reads nothing.
twitch-signed-in-description = You’re signed in with Twitch. The game reads nothing from your account until you allow bans or chat.
# Round PC: the row's note while the game asks our server who is signed
# in on this device, and where it could not (the network, the server).
twitch-checking = Checking…
twitch-unreachable = Couldn’t check: the server didn’t answer
# The row's note where this browser has not asked yet (nothing here says
# it was signed in); its button asks now.
twitch-unasked = Not checked on this device
twitch-check = Check
# The row's button after the server did not answer.
twitch-check-again = Try again
# The row's description then: what it is for, one quiet line.
twitch-about = A room's host connects it from the room's settings (Settings → This room) to keep out the people they banned or blocked on Twitch or to show their chat; a player connects it to see a host's chat (Settings → Battle → Twitch chat in rooms).
# The row's note when connected.
# Variables:
#   $login (String) - the Twitch account
#   $features (String) - what it reads, listed (the feature words below)
twitch-connected = { $login }: { $features }
# What each connected feature is, in a list (lowercase where the language
# has case).
twitch-feature-bans = bans and timeouts
twitch-feature-blocks = blocks
twitch-feature-chat = chat
# The row's button, and the confirmation's (about 12 letters).
twitch-disconnect = Disconnect
# The row's description while connected.
twitch-connected-description = Kept on my server, never in the game; deleted after 30 days unused and when you sign out.
# The confirmation's title and text.
twitch-confirm = Disconnect Twitch access?
twitch-confirm-body = It is deleted from my server and revoked at Twitch. If your room keeps out your Twitch bans or shows your chat, that turns off at once there, and nobody is removed.
# The notice after.
twitch-notice-disconnected = Twitch access disconnected.
