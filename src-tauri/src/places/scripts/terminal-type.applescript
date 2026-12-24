on run argv
	tell application id "com.apple.Terminal"
		repeat with one in windows
			repeat with each in tabs of one
				if tty of each is (item 1 of argv) then
					do script (item 2 of argv) in each
					return "found"
				end if
			end repeat
		end repeat
	end tell
	return "gone"
end run
