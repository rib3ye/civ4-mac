# Move every unit of one type to one square, or upgrade every unit of one type, wherever the units are. Not part of the original game.
# A button in the row of unit orders starts it, a click on a square of the map ends it. The orders go out the same way as a click with the right button:
# selected square by square, so a stack with other units in it is taken apart correctly and a game in the local network stays in step.
from CvPythonExtensions import *

gc = CyGlobalContext()
WIDGET = 8210			# the number of the button
ICON = "Art/Interface/Buttons/Actions/MoveAllType.dds"
UPGRADE = 8211			# the second number of the button for upgrades
UPGRADE_ICON = "Art/Interface/Buttons/Actions/UpgradeAllType.dds"
waiting = None			# the unit type for which a square is being picked
plan = None				# (type, x, y) while the question about guards is open

def me():
	return gc.getGame().getActivePlayer()

def units(iType):
	"all units of the active player of this type that could be sent: (those that can, number aboard ships)"
	pPlayer = gc.getPlayer(me()); found = []; aboard = 0
	(pUnit, it) = pPlayer.firstUnit(False)
	while pUnit:
		if pUnit.getUnitType() == iType and not pUnit.isDead():
			if pUnit.isCargo(): aboard += 1
			else: found.append(pUnit)
		(pUnit, it) = pPlayer.nextUnit(it, False)
	return found, aboard

def say(szText, bGood):
	if bGood: eColor = gc.getInfoTypeForString("COLOR_GREEN")
	else: eColor = gc.getInfoTypeForString("COLOR_YELLOW")
	CyInterface().addMessage(me(), True, 10, szText, "", InterfaceMessageTypes.MESSAGE_TYPE_INFO, None, eColor, -1, -1, False, False)

def button(screen, pUnit, iCount):
	"called when the row of orders for the selected unit is made; returns the number of buttons"
	if pUnit.getOwner() != me(): return iCount
	if gc.getPlayer(me()).getUnitClassCount(pUnit.getUnitClassType()) < 2: return iCount
	if pUnit.getDomainType() != DomainTypes.DOMAIN_IMMOBILE and pUnit.baseMoves() > 0:
		screen.appendMultiListButton("BottomButtonContainer", ICON, 0, WidgetTypes.WIDGET_PYTHON, WIDGET, WIDGET, False)
		iCount += 1
	if choices(pUnit.getUnitType()):
		screen.appendMultiListButton("BottomButtonContainer", UPGRADE_ICON, 0, WidgetTypes.WIDGET_PYTHON, WIDGET, UPGRADE, False)
		iCount += 1
	screen.show("BottomButtonContainer")
	return iCount

def help(eWidgetType, iData1, iData2):
	"the text shown while the mouse rests on the button"
	if eWidgetType != WidgetTypes.WIDGET_PYTHON or iData1 != WIDGET or iData2 not in (WIDGET, UPGRADE): return u""
	pUnit = CyInterface().getHeadSelectedUnit()
	if not pUnit: return u""
	if iData2 == UPGRADE:
		iType = pUnit.getUnitType(); lines = [offer(iType, iTo, l) for (iTo, l) in choices(iType)]
		return u"Upgrade all of this type: %s\n%s\nClick to choose. Nothing is paid before that." % (gc.getUnitInfo(iType).getDescription(), u"\n".join(lines))
	found, aboard = units(pUnit.getUnitType())
	return u"Move all of this type to one square: %d x %s\nClick here, then click the square. Wherever they are now, all of them set off, and keep going each turn until they arrive." % (len(found), gc.getUnitInfo(pUnit.getUnitType()).getDescription())

def pressed(inputClass):
	"True if the click was on our button"
	global waiting
	if inputClass.getNotifyCode() not in (NotifyCode.NOTIFY_CLICKED, NotifyCode.NOTIFY_LISTBOX_ITEM_SELECTED) or inputClass.getData1() != WIDGET or inputClass.getData2() not in (WIDGET, UPGRADE): return False
	pUnit = CyInterface().getHeadSelectedUnit()
	if not pUnit or pUnit.getOwner() != me(): return True
	if inputClass.getData2() == UPGRADE: ask(pUnit.getUnitType()); return True
	waiting = pUnit.getUnitType()
	found, aboard = units(waiting)
	CyInterface().setInterfaceMode(InterfaceModeTypes.INTERFACEMODE_PYTHON_PICK_PLOT)
	say(u"%s: click the square where all %d should go. Esc cancels." % (gc.getUnitInfo(waiting).getDescription(), len(found)), True)
	return True

def passing(pUnit):
	"True if the unit is only on its way through"
	pGroup = pUnit.getGroup()
	return pGroup.getLengthMissionQueue() > 0 and pGroup.getMissionType(0) in (MissionTypes.MISSION_MOVE_TO, MissionTypes.MISSION_ROUTE_TO, MissionTypes.MISSION_MOVE_TO_UNIT)

def guards(lGoing):
	"of these units, one for each of our cities that would be left without any defender"
	keep = []; seen = {}; going = {}
	for pUnit in lGoing: going[pUnit.getID()] = 1
	for pUnit in lGoing:
		pPlot = pUnit.plot(); key = (pPlot.getX(), pPlot.getY())
		if seen.has_key(key) or not pPlot.isCity() or pPlot.getOwner() != me(): continue
		if not (pUnit.getDomainType() == DomainTypes.DOMAIN_LAND and pUnit.baseCombatStr() > 0 and pUnit.canDefend(pPlot)) or passing(pUnit): continue
		seen[key] = 1; bGuarded = False
		for i in range(pPlot.getNumUnits()):
			p = pPlot.getUnit(i)
			if p and p.getOwner() == me() and not going.has_key(p.getID()) and p.getDomainType() == DomainTypes.DOMAIN_LAND and p.baseCombatStr() > 0 and p.canDefend(pPlot) and not passing(p): bGuarded = True; break
		if not bGuarded: keep.append(pUnit.getID())
	return keep

def sort(iType, pTo):
	"(units that can go there, already there, cannot get there, aboard ships)"
	found, aboard = units(iType); go = []; there = 0; cannot = 0; known = {}; room = 0
	if gc.getUnitInfo(iType).getDomainType() == DomainTypes.DOMAIN_AIR and pTo.isCity():
		room = pTo.getPlotCity().getAirUnitCapacity(pTo.getTeam()) - pTo.countNumAirUnits(gc.getGame().getActiveTeam())
	for pUnit in found:
		pFrom = pUnit.plot()
		if pUnit.atPlot(pTo): there += 1; continue
		if pUnit.getDomainType() == DomainTypes.DOMAIN_AIR:
			bCan = len(go) < room and pUnit.canMove() and pUnit.getGroup().canDoInterfaceModeAt(InterfaceModeTypes.INTERFACEMODE_REBASE, pTo)
		else:
			key = (pFrom.getX(), pFrom.getY(), pUnit.getGroup().getNumUnits())
			if not known.has_key(key): known[key] = pUnit.generatePath(pTo, 0, False, None)
			bCan = known[key]
		if bCan: go.append(pUnit)
		else: cannot += 1
	return go, there, cannot, aboard

def picked(pPlot):
	"a square was clicked"
	global waiting, plan
	iType = waiting; waiting = None
	if iType is None: return
	CyInterface().setInterfaceMode(InterfaceModeTypes.INTERFACEMODE_SELECTION)
	if pPlot.isNone() or not pPlot.isRevealed(gc.getGame().getActiveTeam(), False): return
	szName = gc.getUnitInfo(iType).getDescription()
	if pPlot.isVisibleEnemyUnit(me()):
		say(u"%s: an enemy stands on that square. Pick a square beside it." % szName, False); return
	go, there, cannot, aboard = sort(iType, pPlot)
	if not go: report(iType, 0, there, cannot, aboard, 0); return
	keep = guards(go)
	if not keep: send(iType, pPlot, []); return
	plan = (iType, pPlot.getX(), pPlot.getY())
	info = CyPopupInfo(); info.setButtonPopupType(ButtonPopupTypes.BUTTONPOPUP_PYTHON)
	import CvScreensInterface		# the game looks for the answer there
	CvScreensInterface.moveAllTypeAnswered = answered
	info.setOnClickedPythonCallback("moveAllTypeAnswered")
	if len(keep) == 1: szWhere = u"one city would be left without a defender"
	else: szWhere = u"%d cities would be left without a defender" % len(keep)
	info.setText(u"%s: if all %d go, %s." % (szName, len(go), szWhere))
	info.addPythonButton(u"Leave one guard in each, send %d" % (len(go) - len(keep)), "")
	info.addPythonButton(u"Send all %d" % len(go), "")
	info.addPythonButton(u"Cancel", "")
	info.addPopup(me())

def answered(argsList):
	global plan
	iButton = argsList[0]
	if plan is None: return
	(iType, x, y) = plan; plan = None
	if iButton not in (0, 1): return
	pPlot = CyMap().plot(x, y); keep = []
	if iButton == 0: keep = guards(sort(iType, pPlot)[0])
	send(iType, pPlot, keep)

def send(iType, pTo, keep):
	go, there, cannot, aboard = sort(iType, pTo); stacks = {}; order = []; n = 0
	for pUnit in go:
		if pUnit.getID() in keep: continue
		key = (pUnit.getX(), pUnit.getY(), pUnit.movesLeft() > 0)	# those that still can move do not wait for the others
		if not stacks.has_key(key): stacks[key] = []; order.append(key)
		stacks[key].append(pUnit); n += 1
	for key in order:
		CyInterface().clearSelectionList()
		for pUnit in stacks[key]: CyInterface().insertIntoSelectionList(pUnit, False, False, True, False)
		CyGame().selectionListGameNetMessage(GameMessageTypes.GAMEMESSAGE_PUSH_MISSION, MissionTypes.MISSION_MOVE_TO, pTo.getX(), pTo.getY(), 0, False, False)
	CyInterface().clearSelectionList()
	report(iType, n, there, cannot, aboard, len(keep))

def report(iType, n, there, cannot, aboard, stay):
	szName = gc.getUnitInfo(iType).getDescription(); bAir = gc.getUnitInfo(iType).getDomainType() == DomainTypes.DOMAIN_AIR
	parts = [u"%d on the way" % n]
	if there: parts.append(u"%d already there" % there)
	if stay: parts.append(u"%d stay as guards" % stay)
	if cannot: parts.append(u"%d cannot get there" % cannot)
	if aboard: parts.append(u"%d aboard ships stay aboard" % aboard)
	szText = szName + u": " + u", ".join(parts)
	if not n and cannot:
		if bAir: szText += u" (planes need a city with room for them, and moves left this turn)"
		else: szText += u" (mountain, water or a closed border)"
	say(szText + u".", n > 0)


# ---- upgrade all of one type. The original can do it too, unseen: Alt and a click on the unit's upgrade button.
known = {}				# (type, civilization): the types it can ever become
asked = None			# (type, the types offered) while the list is open

def later(iType):
	iCiv = gc.getPlayer(me()).getCivilizationType(); key = (iType, iCiv)
	if not known.has_key(key):
		found = []; todo = [iType]
		while todo:
			info = gc.getUnitInfo(todo.pop())
			for i in range(gc.getNumUnitClassInfos()):
				if info.getUpgradeUnitClass(i):
					t = gc.getCivilizationInfo(iCiv).getCivilizationUnits(i)
					if t >= 0 and t != iType and t not in found: found.append(t); todo.append(t)
		known[key] = found
	return known[key]

def choices(iType):
	"[(new type, [(price, unit)])]: what units of this type could become right now, gold aside; the most experienced units first"
	result = []
	lTypes = later(iType)
	if not lTypes: return result
	pPlayer = gc.getPlayer(me()); all = []
	(pUnit, it) = pPlayer.firstUnit(False)
	while pUnit:
		if pUnit.getUnitType() == iType and not pUnit.isDead(): all.append((-pUnit.getExperience(), pUnit.getID(), pUnit))
		(pUnit, it) = pPlayer.nextUnit(it, False)
	all.sort()
	for iTo in lTypes:
		l = [(x[2].upgradePrice(iTo), x[2]) for x in all if x[2].canUpgrade(iTo, True)]
		if l: result.append((iTo, l))
	return result

def paid(l):
	"those of the list the gold is enough for, and their price"
	iGold = gc.getPlayer(me()).getGold(); go = []; iSum = 0
	for (iPrice, pUnit) in l:
		if iSum + iPrice <= iGold: iSum += iPrice; go.append(pUnit)
	return go, iSum

def offer(iType, iTo, l):
	iAll = 0
	for (iPrice, pUnit) in l: iAll += iPrice
	go, iSum = paid(l); szText = u"%d to %s: %d gold" % (len(l), gc.getUnitInfo(iTo).getDescription(), iAll)
	if not go: szText += u" (you have %d, not enough for one)" % gc.getPlayer(me()).getGold()
	elif len(go) < len(l): szText += u" (you have %d, enough for %d)" % (gc.getPlayer(me()).getGold(), len(go))
	return szText

def ask(iType):
	global asked
	found = choices(iType)
	if not found: return
	can = [(iTo, l) for (iTo, l) in found if paid(l)[0]]; asked = (iType, [iTo for (iTo, l) in can])
	n = gc.getPlayer(me()).getUnitClassCount(gc.getUnitInfo(iType).getUnitClassType())
	info = CyPopupInfo(); info.setButtonPopupType(ButtonPopupTypes.BUTTONPOPUP_PYTHON)
	import CvScreensInterface
	CvScreensInterface.upgradeAllTypeAnswered = chosen
	info.setOnClickedPythonCallback("upgradeAllTypeAnswered")
	szText = u"Upgrade all %s? You have %d. Upgraded units cannot move again this turn." % (gc.getUnitInfo(iType).getDescription(), n)
	if max([len(l) for (iTo, l) in found]) < n: szText += u" Units that already moved, or stand outside your borders, cannot be upgraded now."
	for (iTo, l) in found:
		if len(paid(l)[0]) < len(l): szText += u"\n\n" + offer(iType, iTo, l) + u"."
	info.setText(szText)
	for (iTo, l) in can:		# without a picture, so that they look like buttons
		go, iSum = paid(l); info.addPythonButton(u"Upgrade %d to %s for %d gold" % (len(go), gc.getUnitInfo(iTo).getDescription(), iSum), "")
	info.addPythonButton(u"Cancel", "")
	info.addPopup(me())

def chosen(argsList):
	global asked
	iButton = argsList[0]
	if asked is None: return
	(iType, lTypes) = asked; asked = None
	if iButton < 0 or iButton >= len(lTypes): return
	iTo = lTypes[iButton]; szName = gc.getUnitInfo(iType).getDescription(); szTo = gc.getUnitInfo(iTo).getDescription()
	for (t, l) in choices(iType):
		if t != iTo: continue
		go, iSum = paid(l)
		for pUnit in go:
			CyInterface().clearSelectionList(); CyInterface().insertIntoSelectionList(pUnit, False, False, True, False)
			CyGame().selectionListGameNetMessage(GameMessageTypes.GAMEMESSAGE_DO_COMMAND, CommandTypes.COMMAND_UPGRADE, iTo, -1, 0, False, False)
		CyInterface().clearSelectionList()
		if go: say(u"%s: %d upgraded to %s for %d gold." % (szName, len(go), szTo, iSum), True)
		if len(go) < len(l): say(u"%s: not enough gold for %d more." % (szName, len(l) - len(go)), False)
