# "Text Size" in Options, Graphics. Not part of the original game. The program makes the letters bigger (crates/rt/src/textsize.rs)
# when it starts; here are the choice itself and the places that are too narrow for bigger letters. At 100 % everything here gives back what the original has, except where the original itself cuts names off: `rows` (city screen), `box` and `cell` (box at the bottom left).
FILE = "C:\\Documents\\My Games\\Beyond the Sword\\text size.txt"
SIZES = (100, 110, 120, 130)

def read():
	try:
		f = open(FILE); n = int(f.read()); f.close()
	except: n = 100
	if n < 100 or n > 150: n = 100
	return n

def letters():
	"the interface as a whole grows (crates/rt/src/size.rs); this is what is left for the letters alone: 100 unless the screen is small"
	try:
		f = open("C:\\Temp\\letters.txt"); n = int(f.read()); f.close(); return n
	except: return read()

now = letters()		# what this run of the game uses: read once, at the start

def chosen():
	"the line of the list that is chosen"
	n = read(); best = 0
	for i in range(len(SIZES)):
		if SIZES[i] <= n: best = i
	return best

def names():
	"the sizes for the list"
	return (u"Normal", u"110 %", u"120 %", u"130 %")

def changed(n):
	"the program has new letters (Cmd and + or -, or the list in Options): the places kept from the start, then everything on the screen again"
	global now
	now = n; aWide.clear()
	import CvScreensInterface as S
	from CvPythonExtensions import CyGame, CyInterface, InterfaceDirtyBits
	try:
		o = S.infoScreen; o.X_TOP_CITIES_TAB = w(425, 415); o.X_STATS_TAB = w(663, 735); d = w(150, 168) - o.W_DEMO_DROPDOWN
		for a in ("W_DEMO_DROPDOWN", "W_ZOOM_DROPDOWN", "W_LEGEND", "X_GRAPH", "X_LEFT_BUTTON", "X_LEFT_LABEL"): setattr(o, a, getattr(o, a) + d)
		o.W_GRAPH -= d
	except AttributeError: pass
	if CyGame().getActivePlayer() == -1: screens(S, ("hallOfFameScreen",)); return
	from CvPythonExtensions import CyGInterfaceScreen, CyTranslator, FontTypes, WidgetTypes
	import CvUtil, CvScreenEnums
	m = CyGInterfaceScreen("MainInterface", CvScreenEnums.MAIN_INTERFACE)
	for a, t, y in (("TradeRouteListLabel", "TXT_KEY_HEADING_TRADEROUTE_LIST", 165), ("BuildingListLabel", "TXT_KEY_CONCEPT_BUILDINGS", 295)): # the only two texts that are set just once; the city screen shows them again
		m.setLabel(a, "Background", CyTranslator().getText(t, ()), CvUtil.FONT_CENTER_JUSTIFY, 129, y, -0.1, FontTypes.SMALL_FONT, WidgetTypes.WIDGET_GENERAL, -1, -1)
		m.hide(a)
	for b in dir(InterfaceDirtyBits): # (not the music's: that would begin another song)
		if b.endswith('_DIRTY_BIT') and not b.startswith('Selection') and b != 'Soundtrack_DIRTY_BIT': CyInterface().setDirty(getattr(InterfaceDirtyBits, b), True)
	if CyGame().getWinner() != -1: return
	if CyInterface().isInAdvancedStart(): # its panel at the top left is made just once
		try: o = S.worldBuilderScreen; o.clearSideMenu(); o.setSideMenu()
		except:
			import traceback
			traceback.print_exc()
	screens(S, ("religionScreen", "corporationScreen", "civicScreen", "financeAdvisor", "militaryAdvisor", "espionageAdvisor", "victoryScreen", "techChooser", "domesticAdvisor", "foreignAdvisor", "infoScreen", "pediaMainScreen", "spaceShip", "hallOfFameScreen"))

def screens(S, names):
	for name in names:
		try: again(name, getattr(S, name))
		except:
			import traceback
			traceback.print_exc()

def again(name, o):
	"an open screen is closed and opened at the same place, because it measured its places with the old letters"
	from CvPythonExtensions import CyGInterfaceScreen
	import CvScreenEnums as E
	if name == "techChooser": s = CyGInterfaceScreen("TechChooser", E.TECH_CHOOSER)
	elif name == "domesticAdvisor": s = CyGInterfaceScreen("DomesticAdvisor", E.DOMESTIC_ADVISOR)
	elif name == "spaceShip": s = CyGInterfaceScreen("SpaceShipScreen", E.SPACE_SHIP_SCREEN)
	else: s = o.getScreen()
	if name == "techChooser": o.iCivSelected = -1 # kept while closed: built anew next time
	if not s.isActive(): return
	if name == "civicScreen" and o.m_paeCurrentCivics != o.m_paeOriginalCivics: return
	s.hideScreen()
	if name == "foreignAdvisor": o.interfaceScreen(o.iScreen)
	elif name == "infoScreen": o.showScreen(-1, o.iActiveTab, 0)
	elif name == "spaceShip": o.interfaceScreen(o.activeProject)
	elif name == "hallOfFameScreen": o.interfaceScreen(o.bAllowReplay)
	elif name == "pediaMainScreen":
		if o.pediaHistory:
			a, b = o.pediaHistory.pop()
			o.pediaJump(a, b, False)
	else: o.interfaceScreen()

def choose(i):
	f = open(FILE, "w"); f.write(str(SIZES[i])); f.close()

def w(iNormal, iBig):
	"a place: as in the original, or with the biggest letters; in between for sizes in between"
	return iNormal + (iBig - iNormal) * (min(now, 130) - 100) / 30

def f(szText, iFont=0):
	"text for a narrow place: one step smaller letters, or font iFont where the text names none"
	if now == 100: return szText
	if iFont: return u"<font=%d>" % iFont + szText + u"</font>"
	return smaller(szText)

def smaller(szText): return szText.replace("<font=2>", "<font=1>").replace("<font=3>", "<font=2>").replace("<font=3b>", "<font=2b>").replace("<font=4b>", "<font=3b>")

def width(szText, iFont=2):
	"how wide the game draws a text; iFont where the text names none (labels and tables without a font of their own have 2)"
	from CvPythonExtensions import CyInterface
	if szText.find("<font") == -1: szText = u"<font=%d>" % iFont + szText + u"</font>"
	return CyInterface().determineWidth(szText)

def fit(szText, iRoom, iFont=0, iOwn=2, bAlways=False):
	"a text, or where there is no room for it the same in smaller letters; iFont where the original puts a font around it, iOwn what a text without one has (labels 2, texts to click on 3); bAlways: at 100 % too, where the original cuts it off (\"Intelligence Ag...\")"
	if iFont: szText = u"<font=%d>" % iFont + szText + u"</font>"
	if now == 100 and not bAlways or width(szText, iOwn) <= iRoom: return szText
	if szText.find("<font") == -1: szText = u"<font=%d>" % iOwn + szText + u"</font>"
	s = smaller(szText)
	if width(s) > iRoom: s = smaller(s)
	for a, b in (("<font=1>", "<font=0b>"), ("<font=0b>", "<font=0>")):		# two kinds of letters that never grow (textsize.rs)
		if width(s) > iRoom: s = s.replace(a, b)
	return s

PAD = 17		# what a column of a table needs besides its text

def column(x, iWidth):
	"what stands in a column of a table"
	if now == 100: return x
	return fit(u"%s" % (x,), iWidth - PAD)

iLeft = 100		# the first column of the box at the bottom left, and the second
iRight = 75

def box(iColumn, iNormal, bCity=False):
	"the columns of the box at the bottom left: in a list (a stack, a queue) the names get the room, otherwise the values"
	global iLeft, iRight
	if iColumn == 1: return iRight
	from CvPythonExtensions import CyInterface, CyTranslator, DomainTypes
	iAll = w(175, 189); p = CyInterface().getHeadSelectedUnit()
	if bCity or not p or CyInterface().getLengthSelectionList() > 1 or p.getGroup().getLengthMissionQueue() > 1:
		iRight = PAD + width(u"(00)"); iLeft = max(iAll - iRight, iNormal)
	else:
		iLeft = 0; a = ["STRENGTH", "MOVEMENT", "LEVEL", "EXPERIENCE"]
		if p.getDomainType() == DomainTypes.DOMAIN_AIR: a[0] = "AIR_STRENGTH"
		for t in a: iLeft = max(iLeft, PAD + width(CyTranslator().getText("INTERFACE_PANE_" + t, ())))
		iRight = max(iAll - iLeft, w(75, 86)); iLeft = iAll - iRight
	return iLeft

aRows = {}

def row(szTable, iRow, szLeft, szRight, eWidget, iData):
	"city screen, Trade Routes and Buildings: a line of the list, for `rows`"
	if iRow == 0: aRows[szTable] = []
	aRows[szTable].append((szLeft, szRight, eWidget, iData))

aWide = {}		# how wide the texts of these lists are, once measured

def rows(screen, szTable, iRows):
	"these lists have 226 dots for two columns. Where a line has no room for its two texts (\"Public Transport...\" in the original), the border between the columns moves; what is still too long loses its commas or gets smaller letters; what has no room even so stays as in the original"
	a = aRows.get(szTable, [])
	if not a or len(a) != iRows: return
	import CvUtil
	if len(aWide) > 2000: aWide.clear()
	aNeed = []
	for i in range(iRows):
		for k in (0, 1):
			t = a[i][k]
			if not t: continue
			aTry = [u"<font=1>" + t + u"</font>"]
			if k and t.find(u", ") != -1: t = t.replace(u", ", u" "); aTry.append(u"<font=1>" + t + u"</font>")
			aTry += [u"<font=0b>" + t + u"</font>", u"<font=0>" + t + u"</font>"]
			for s in aTry:
				if not aWide.has_key(s): aWide[s] = width(s) + PAD
			aNeed.append((i, k, aTry))
	def way(k, aTry, x):
		"which of the ways to write a text has room when the border is at x; none: how much is cut off (temples with many kinds of yield, in the original too)"
		iRoom = (x, 226 - x)[k]
		for i in range(len(aTry)):
			if aWide[aTry[i]] <= iRoom: return i
		return 20 + (aWide[aTry[-1]] - iRoom) / 8
	def bad(x): return sum([way(k, aTry, x) for (i, k, aTry) in aNeed])
	iLeft = w(108, 139); iBest = bad(iLeft)
	if iBest == 0: return
	for x in range(90, 180, 3):
		if iBest > 0:
			i = bad(x)
			if i < iBest: iLeft, iBest = x, i
	screen.setTableColumnHeader(szTable, 0, u"", iLeft); screen.setTableColumnHeader(szTable, 1, u"", 226 - iLeft)
	for (i, k, aTry) in aNeed:
		n = way(k, aTry, iLeft)
		if n >= 20: n = (0, len(aTry) - 1)[now > 100]
		if n: screen.setTableText(szTable, k, i, aTry[n], "", a[i][2], a[i][3], -1, (CvUtil.FONT_LEFT_JUSTIFY, CvUtil.FONT_RIGHT_JUSTIFY)[k])

def pane(iNormal):
	"how wide the lists of the Civilopedia are"
	return w(iNormal, iNormal + 20)

def name(szName, iPane, nColumns):
	"a name in these lists, after its picture (24 dots): in smaller letters where the column is too narrow"
	s = f(u"<font=3>" + szName + u"</font>")
	s = fit(s, pane(iPane) / nColumns - 24 - PAD - 2)
	return s

def tech(szText, iTech):
	"a name in the tree of technologies, with its place in the queue and the turns: at the right end of its box are the pictures of the others that it needs"
	if now == 100: return szText
	from CvPythonExtensions import CyGlobalContext
	gc = CyGlobalContext(); iRoom = 150
	for j in range(gc.getNUM_AND_TECH_PREREQS()):
		if gc.getTechInfo(iTech).getPrereqAndTechs(j) > -1: iRoom -= 27
	return fit(szText, iRoom)

def web(xLeaders, fRadius, fAngle, iBase, bRhye=False):
	"Foreign Advisor, Relations: the leaders stand in half a circle. Marks for the letters of their names and of the line below: as big as the way from one to the next allows, but no smaller than in the original"
	n = len(xLeaders); aOld = (3, 2); iMove = 0
	if bRhye and n >= 16: aOld = (1, 1); iMove = 6 # Rhye's and Fall has smaller letters for many, and moves the names apart
	elif bRhye and n >= 12: aOld = (2, 2); iMove = 3
	if now == 100 or n < 2: return u"<font=%d>" % aOld[0], u""
	import math
	from CvPythonExtensions import CyGlobalContext, CyTranslator
	gc = CyGlobalContext(); x = [(u"", u"")] * n; iTeam = gc.getPlayer(iBase).getTeam(); r = []
	for iPlayer in xLeaders.keys():
		p = gc.getPlayer(iPlayer); s = u""
		if iPlayer != iBase:
			s = u" (" + gc.getAttitudeInfo(p.AI_getAttitude(iBase)).getDescription()
			if gc.getTeam(p.getTeam()).isVassal(iTeam): s += u", " + CyTranslator().getText("TXT_KEY_MISC_VASSAL_SHORT", ())
			elif gc.getTeam(iTeam).isVassal(p.getTeam()): s += u", " + CyTranslator().getText("TXT_KEY_MISC_MASTER", ())
			s += u")"
		if bRhye: x[xLeaders[iPlayer]] = (p.getCivilizationDescription(0), s)
		else: x[xLeaders[iPlayer]] = (p.getName(), s)
	aX = [fRadius * math.cos(fAngle * i) - iMove * min(5, max(-5, i + 1 - n / 2)) for i in range(n)]; aY = [fRadius * math.sin(fAngle * i) for i in range(n)]
	for k in (0, 1):
		for (iFont, iPoints) in ((3, 16), (2, 14), (1, 12), (0, 14), (0, 12)):
			sMark = u"<font=%d>" % iFont; iSize = (iPoints * now + 50) / 100
			if iFont == 0: # the letters that never grow (textsize.rs): 14 dots at 120 and 130 %, and 12
				iSize = iPoints
				if iPoints == 14:
					sMark = u"<font=0b>"
					if now < 120: continue
			if iFont > aOld[k] or iSize < (12, 14, 16)[aOld[k] - 1]: continue
			sBest = sMark; w0 = [width(sMark + y[k] + u"</font>") for y in x]; bRoom = True
			for i in range(n - 1):
				if abs(aY[i] - aY[i + 1]) < 45 and w0[i] + w0[i + 1] > 2 * abs(aX[i] - aX[i + 1]) - 8: bRoom = False
			if bRoom: break
		r.append(sBest)
	return r[0], r[1]

def mood(szMark, szText):
	"the line below a leader's name with these letters"
	if not szMark: return szText
	return szMark + szText.replace("<font=1>", "").replace("</font>", "") + u"</font>"

def alike(szText, aszAll, iRoom):
	"a line of a list whose lines all get the same letters: the biggest with which the longest of them fits"
	if now == 100: return szText
	for i in (3, 2, 1):
		iWide = 0
		for t in aszAll: iWide = max(iWide, width(t, i))
		if iWide <= iRoom: break
	return u"<font=%d>" % i + szText + u"</font>"

def lines(szText, iRoom, iHigh, iLine=112):
	"a text in a box of its own, broken into lines: the biggest letters with which it is no higher than the box; iLine: how far apart the lines stand, in hundredths of the letters' size (Final Frontier 112, the others 133)"
	if now == 100: return szText
	for (i, iPoints) in ((3, 16), (2, 14), (1, 12)):
		iWide, iLines = 0, 0
		for szPart in szText.split("\n"):
			for szWord in szPart.split(" "):
				iWord = width(szWord + u" ", i)
				if iWide > 0 and iWide + iWord > iRoom: iWide, iLines = 0, iLines + 1
				iWide += iWord
			iWide, iLines = 0, iLines + 1
		if iLines * iPoints * now * iLine / 10000 <= iHigh: break
	return u"<font=%d>" % i + szText + u"</font>"

def cell(iColumn, szText):
	"a text for these columns"
	return fit(szText, (iLeft, iRight)[iColumn] - PAD, 0, 2, True)

iClock = 0		# how much wider than in the original the panel at the top right is

def clock(screen, szText, xResolution):
	"the line at the top right (turn, year, the clock if wanted): the panel gets as wide as the line needs; where the research bar is in the way the line gets smaller letters"
	global iClock
	s = szText
	for c in "123456789": s = s.replace(c, "0")		# so that it does not move with every second
	iNeed = width(s) + 56 + 12 - 278
	iWide = max(0, min(iNeed, xResolution / 2 - 535))
	if iWide != iClock:
		iClock = iWide
		screen.setPanelSize("InterfaceTopRight", xResolution - 286 - iWide, -2, 286 + iWide, 60)
		screen.setPanelSize("InterfaceTopCenter", 275, -2, xResolution - 550 - iWide, 48)
	if iNeed > iWide: return fit(szText, 278 - 56 - 6 + iWide)
	return szText

def links(aszText, iStep, iEnd):
	"the middles of a row of words: evenly spaced as in the original, or by their lengths"
	if now == 100: return [iStep / 2 + i * iStep for i in range(len(aszText))]
	iAll = 0
	for s in aszText: iAll += len(s) + 2
	iEnd -= 75; r = []; x = 0
	for s in aszText:
		r.append((2 * x + len(s) + 2) * iEnd / (2 * iAll)); x += len(s) + 2
	return r

def city(szText):
	"the first line of a city in the list of the five best: smaller, so that the second fits under it"
	if now == 100: return szText
	i = szText.find("\n")
	return f(szText[:i]) + "\n" + f(szText[i + 1:], 1)

def hall(iColumn, iNormal):
	"the columns of the Hall of Fame"
	return w(iNormal, (20, 175, 112, 104, 84, 120, 100, 90, 110, 100)[iColumn])

def count():
	"how many of a resource a city has: no room for the brackets"
	if now == 100: return u"(%d)"
	return u"%d"
