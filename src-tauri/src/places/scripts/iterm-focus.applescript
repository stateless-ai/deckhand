on run argv
	tell application id "com.googlecode.iterm2"
		repeat with one in windows
			repeat with each in tabs of one
				repeat with pane in sessions of each
					if tty of pane is (item 1 of argv) then
						if miniaturized of one then set miniaturized of one to false
						tell one to select
						tell each to select
						tell pane to select
						activate
						return "found"
					end if
				end repeat
			end repeat
		end repeat
	end tell
	return "gone"
end run
