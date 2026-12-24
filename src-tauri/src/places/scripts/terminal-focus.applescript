on run argv
	tell application id "com.apple.Terminal"
		repeat with one in windows
			repeat with each in tabs of one
				if tty of each is (item 1 of argv) then
					if miniaturized of one then set miniaturized of one to false
					set selected of each to true
					set index of one to 1
					activate
					return "found"
				end if
			end repeat
		end repeat
	end tell
	return "gone"
end run
