# Writes a notification database like the one Windows keeps: 2 waiting, 1 expired, 3 badges of which one is empty.
import os, sqlite3, sys, time
if os.path.exists(sys.argv[1]): os.remove(sys.argv[1])
now = int((time.time() + 11644473600) * 1e7); day = 864000000000
T = b'<toast><visual><binding template="ToastGeneric"><text>%s</text><text>%s</text></binding></visual></toast>'
d = sqlite3.connect(sys.argv[1])
d.execute('CREATE TABLE NotificationHandler(RecordId INTEGER PRIMARY KEY, PrimaryId TEXT)')
d.execute('CREATE TABLE Notification("Order" INTEGER PRIMARY KEY, HandlerId INTEGER, Type TEXT, Payload BLOB, ExpiryTime INT64, ArrivalTime INT64)')
d.executemany('INSERT INTO NotificationHandler VALUES(?,?)', [(1, 'Mail_abc!App'), (2, 'Chat_abc!App'), (3, 'Old_abc!App')])
d.executemany('INSERT INTO Notification(HandlerId,Type,Payload,ExpiryTime,ArrivalTime) VALUES(?,?,?,?,?)', [
    (1, 'toast', T % (b'Meeting moved', b'It starts at 15:00 now, in the small room next to the kitchen &amp; not upstairs, so please bring the slides'), now + day, now - 100),
    (2, 'toast', T % (b'Anna', 'Zażółć gęślą jaźń'.encode()), 0, now - 50), (2, 'toast', b'<toast/>', now - 10, now - 200),
    (1, 'badge', b'<badge value="7"/>', 0, now), (2, 'badge', b"<badge version='1' value='newMessage'/>", now + day, now), (3, 'badge', b'<badge value="0"/>', 0, now)])
d.commit()
