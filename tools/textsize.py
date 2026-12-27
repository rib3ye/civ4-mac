#!/usr/bin/env python3
"""textsize.py [folder] : puts "Text Size" into the working copy of the game (game/run), and room for bigger letters into the screens that have too little. Runs after buttons.py.
The code is extras/TextSize.py; at the normal size all these places keep the original's numbers. Mods with own copies of these screens get the same."""
import glob, os, re, sys
os.chdir(os.path.dirname(os.path.abspath(__file__)) + '/..'); R = sys.argv[1] if len(sys.argv) > 1 else 'game/run'; B = f'{R}/Beyond the Sword'
T = 'TextSize.'
def rx(a, b, n=None): return (a, b, n)
LABEL = [rx(r'(setLabelAt\("", szArea, )(.+?)(, CvUtil\.FONT_LEFT_)', r'\1TextSize.f(\2, 1)\3'), rx(r'(setLabelAt\("", szArea, )(.+?)(, CvUtil\.FONT_CENTER_)', r'\1TextSize.fit(TextSize.f(\2, 1), self.DX_XX - 5)\3')] # what stands left of the columns, and what stands in them
def columns(x): return [(a, b.replace('DX_XX', x), n) for a, b, n in LABEL]
def conditions(m): # Victory: the table of the conditions has six columns; the list of resolutions before it has two others
    s = m.string[:m.start()]; return m[0] if s.rfind('TABLE_WIDTH_5') < s.rfind('TABLE2_WIDTH_1') else f'{m[1]}TextSize.column({m[3]}, self.TABLE_WIDTH_{m[2]}){m[4]}'
SCREENS = {
 'CvMainInterface.py': [
    rx(r'(addPanel\( "InterfaceTopRight", u"", .+\n)', r'\1\t\tTextSize.iClock = 0\n'), rx(r'(screen\.setLabel\( "TimeText", "Background", )g_szTimeText', r'\1TextSize.clock(screen, g_szTimeText, xResolution)'),
    rx(r'(setButtonGFC\( szString1, u"", "", )70', r'\1TextSize.w(70, 84)'), rx(r'(setButtonGFC\( szString2, u"", "", )90', r'\1TextSize.w(90, 104)'), rx(r'(szOutText, CvUtil\.FONT_LEFT_JUSTIFY, )112', r'\1TextSize.w(112, 126)'),
    rx(r'("SelectedUnitText", 3, 10, yResolution - 109, )183', r'\1TextSize.w(183, 199)'), rx(r'("SelectedCityText", 3, 10, yResolution - 139, )183', r'\1TextSize.w(183, 199)'),
    rx(r'("SelectedUnitText", ([01]), u"", )(\d+)', r'\1TextSize.box(\2, \3)'), rx(r'("SelectedCityText", ([01]), u"", )(\d+)', r'\1TextSize.box(\2, \3, True)'),
    rx(r'(setTableText\( "Selected(?:Unit|City)Text", ([01]), iRow, )(sz\w+)', r'\1TextSize.cell(\2, \3)'),
    rx(r'(screen\.setText\( "SelectedUnitLabel", "Background", )(.+?)(, CvUtil\.FONT_LEFT_JUSTIFY, 18, yResolution - )137', r'\1TextSize.fit(\2, TextSize.w(174, 196), 0, 3)\3TextSize.w(137, 140)'),
    rx(r'175(, yResolution - 138, )123(, 132,)', r'TextSize.w(175, 190)\1TextSize.w(123, 114)\2'),
    rx(r'(screen\.setLabel\( "(?:Culture|Nationality)Text", "Background", )szBuffer', r'\1TextSize.fit(szBuffer, 208)'), rx(r'(screen\.setLabel\( "GreatPeopleText", "Background", )szBuffer', r'\1TextSize.fit(szBuffer, 182)'),
    rx(r'(screen\.setLabel\( "(?:Health|Happiness|PopulationInput|ProductionInput)Text", "Background", )szBuffer', r'\1TextSize.fit(szBuffer, 128)'), rx(r'(CvUtil\.FONT_LEFT_JUSTIFY, xResolution - iCityCenterRow1X \+ )6', r'\1TextSize.w(6, 2)'),
    rx(r'("(?:TradeRoute|BuildingList)Table", 0, u"", )108', r'\1TextSize.w(108, 139)'), rx(r'("(?:TradeRoute|BuildingList)Table", 1, u"", )118', r'\1TextSize.w(118, 87)'),
    rx(r'(\t+)(screen\.setTableText\( ("(?:TradeRoute|BuildingList)Table"), 1, (\w+), "<font=1>" \+ szRightBuffer \+ "</font>", "", (WidgetTypes\.\w+), i, -1, CvUtil\.FONT_RIGHT_JUSTIFY \)\n)', r'\1\2\1TextSize.row(\3, \4, szLeftBuffer, szRightBuffer, \5, i)\n'),
    rx(r'(\t+)(if \( iNum(Building|TradeRoute)s > g_iNum\3s \):)', lambda m: f'{m[1]}TextSize.rows(screen, "{dict(Building="BuildingList").get(m[3], m[3])}Table", iNum{m[3]}s)\n{m[1]}{m[2]}'),
    rx(r'(szTempBuffer = )u"\(%d\)"( %\( pHeadSelectedCity\.getNumBonuses\(i\) \))', r'\1TextSize.count()\2'),
    rx(r'(setLabel\( "UnassignedLabel", "Background", )szText', r'\1TextSize.fit(szText, 118)'), # the same: beside the picture of the chosen planet
    rx(r'("PlanetAssignConstructionLabel", )szText(, xResolution - 215, g_iFFStartY \+ 142, )(215, 48)', r'\1TextSize.lines(szText, 200, 48)\2\3'),
    rx(r'("PlanetAssignConstructionLabel", )szText(, xResolution - 240, g_iFFStartY \+ 142, )(240, 190)', r'\1TextSize.lines(szText, 222, 190)\2\3'),
    rx(r'(iX \+= 49\n\t+iY \+= )42', r'\1TextSize.w(42, 38)'), # Final Frontier: how many live on a planet
    rx(r'(yTimerTitleLocation)(, -0\.3)', r'\1 + TextSize.w(0, 5)\2'), rx(r'(yEnemyCounterLocation)(, -0\.3)', r'\1 + TextSize.w(0, 10)\2'), # Defense: round, time and enemies at the top right
    rx(r'(xResolution \+ xTimerLocation - )170(, yRoundCounterLocation - 5, )180, 60', r'\1TextSize.w(170, 215)\2TextSize.w(180, 225), TextSize.w(60, 72)'),
    # resources, middle column: "(15)" ran into "+2" in the original too; the column begins 7 further left, where the first one is empty
    rx(r'("BonusPane0", u"", u"", True, False, xResolution - 244, \d+, )57\b', r'\g<1>50'), rx(r'("BonusPane1", u"", u"", True, False, xResolution - )187(, \d+, )68\b', r'\g<1>194\g<2>75'),
    rx(r'("BonusBack1", u"", xResolution - )191', r'\1TextSize.w(198, 200)'), rx(r'("BonusBack1", szTempBuffer, CvUtil\.FONT_RIGHT_JUSTIFY, )62', r'\1TextSize.w(69, 73)')],
 'CvExoticForeignAdvisor.py': [
    rx(r'\t\txLink = self\.DX_LINK / 2;', '\t\txLinks = TextSize.links([localText.getText(self.TXT_KEY_DICT[s], ()) for s in self.ORDER_LIST], self.DX_LINK, self.X_EXIT)'),
    rx(r'(\t\t\tszScreen = self\.ORDER_LIST\[i\]\n)', r'\1\t\t\txLink = xLinks[i]\n'), rx(r'\t\t\txLink \+= self\.DX_LINK\n', '')],
 'CvForeignAdvisor.py': [rx(r'(\t\t# draw other leaderheads\n)', lambda m: m[1] + f"\t\tszNames, szMoods = TextSize.web(leaderMap, fRadius, deltaTheta, (self.iActiveLeader, self.iSelectedLeader)[bSingleLeaderSelected]{', True' if '#Rhye' in m.string else ''})\n"),
    rx(r'(\n\t+szText = )u"<font=[123]>"( \+ player\.get(?:Name\(\)|CivilizationDescription\(0\)) \+ u"</font>"\n)', r'\1szNames\2'), rx(r'(\n\t+screen\.setLabel\(szName, "", )szText(, CvUtil\.FONT_CENTER_JUSTIFY, fX \+ iLeaderWidth/2(?: \+ iOffsetX)?, fY \+ iLeaderHeight \+ 25)', r'\1TextSize.mood(szMoods, szText)\2')],
 'CvEspionageAdvisor.py': [
    rx(r'(screen\.setLabelAt\( szName, attach, )szText', r'\1TextSize.f(szText)'), rx(r'(0, 85, iY - 1)', r'\1 + TextSize.w(0, 4)'), rx(r'(0, 85, iY)(, self)', r'\1 + TextSize.w(0, 3)\2'),
    rx(r'0, 247, iY - 1,', '0, TextSize.w(247, 270), iY - 1 + TextSize.w(0, 4),'), rx(r'0, 247, iY - 14', '0, TextSize.w(247, 270), iY - 14'),
    rx(r'(, true, )30\)', r'\1TextSize.w(30, 36))'), rx(r'(self\.H_NAME_PANEL = )30', r'\1TextSize.w(30, 36)'), rx(r'(self\.W_SCROLL\s*= )360', r'\1TextSize.w(360, 384)'), rx(r'(self\.X_SCROLL = self\.X_LEFT_PANE \+ )20', r'\1TextSize.w(20, 12)'), rx(r'(, (?:53|68), iY \+ 1)', r'\1 + TextSize.w(0, 4)'),
    rx(r'TextSize\.f\(szText\)(, 0, iX \+ 55)', r'TextSize.fit(TextSize.f(szText), 211)\1'), rx(r'(setTableText\(sz(?:Effects|Missions)Table, 0, iRow, )szText', r'\1TextSize.fit(szText, self.W_TABLE_0 - TextSize.PAD)'),
    rx(r'(setTableText\(sz(?:Effects|Missions)Table, 2, iRow, )str\(iCost\)', r'\1TextSize.column(str(iCost), self.W_TABLE_2)')], # five figures have no room (Next War: 35334)
 'CvCorporationScreen.py': columns('DX_CORPORATION') + [rx(r'(\t\txLoop = self\.X_CORPORATION_START)', r'\1 + TextSize.w(0, 13)')], # "Date Founded:" needs room before the first column
 'CvReligionScreen.py': columns('DX_RELIGION') + [rx(r'(screen\.setText\(szName, szArea, )szLabel', r'\1TextSize.f(szLabel, 2)')],
 'IconGrid.py': [rx(r'"<font=3>" \+ (self\.header\[startIndex \+ offset\]) \+ "</font>"', r'TextSize.f("<font=3>" + \1 + "</font>")')],
 'CvCivicsScreen.py': [rx(r'(self\.getCivicsTextName\(j\), "", )(gc\.getCivicInfo\(j\)\.getDescription\(\))', r'\1TextSize.fit(TextSize.f(\2, 2), self.HEADINGS_WIDTH - self.BUTTON_SIZE - self.TEXT_MARGIN - 6)'),
    rx(r'u"<font=3>" \+ (gc\.getCivicInfo\(self\.m_paeDisplayCivics\[iCivicOption\]\)\.getDescription\(\)\.upper\(\)) \+ u"</font>"', r'TextSize.fit(\1, self.HEADINGS_WIDTH - 12, 3)')],
 'CvInfoScreen.py': [
    rx(r'(self\.X_STATS_TAB\s*= )663', r'\1TextSize.w(663, 735)'), rx(r'(self\.W_DEMO_DROPDOWN\s*= )150', r'\1TextSize.w(150, 168)'), rx(r'(self\.X_TOP_CITIES_TAB\s*= )425', r'\1TextSize.w(425, 415)'),
    rx(r'(\t\t\tscreen\.addMultilineText\(self\.szCityNameWidgets\[iWidgetLoop\], )szCityDesc,', r'\1TextSize.city(szCityDesc),'),
    rx(r'(, )u"<font=2>" \+ str \+ u"</font>"(\s+, CvUtil\.FONT_LEFT_JUSTIFY\s+, self\.X_LEGEND)', r'\1TextSize.fit(str, self.W_LEGEND - self.X_LEGEND_TEXT - 4, 2)\2'),
    rx(r'(setTableColumnHeader\(sz\w+, \d, )(self\.TEXT_\w+)', r'\1TextSize.f(\2, 2)')],
 'CvTechChooser.py': [rx(r'(screen\.setTextAt\( szTechID, (?:szTechRecord|"TechList"), )szTechString,', r'\1TextSize.tech(szTechString, i),')],
 'CvDawnOfMan.py': [rx(r'("NameText", )szNameText', r'\1TextSize.f(TextSize.f(szNameText), 2)'),
    rx(r'("NameText", .+?self\.X_LEADER_TITLE_TEXT)(, self\.Y_LEADER_TITLE_TEXT)(, self\.W_LEADER_TITLE_TEXT)', r'\1 - TextSize.w(0, 70)\2 - TextSize.w(0, 6)\3 + TextSize.w(0, 140)'), rx(r'(self\.Y_STATS_TEXT\+)30', r'\1TextSize.w(30, 36)'), # room above and below "Starting Technologies:"
    rx(r'(self\.X_STATS_TEXT \+ )200', r'\1TextSize.w(200, 232)'), # Final Frontier has the pictures next to it
    # Rhye's and Fall has no names there, but a bar for the turns that the computer plays, right below the text: the window gets higher
    rx(r"(\t\t'Use a popup to display the opening text'\n)", lambda m: m[1] + ('\t\tself.H_MAIN_PANEL = TextSize.w(350, 390); self.H_TEXT_PANEL = self.H_MAIN_PANEL - 35; self.Y_EXIT = self.Y_MAIN_PANEL + TextSize.w(290, 330)\n' if 'TXT_KEY_RHYES' in m.string else '')),
    rx(r'(bodyString = )(localText\.getText\("TXT_KEY_RHYES_DAWN_OF_MAN_TEXT", .+)', r'\1TextSize.lines(\2, 470, TextSize.w(130, 168), 133)'), rx(r'("ProgressBar", 300, )400', r'\1TextSize.w(400, 440)'), rx(r'(FONT_CENTER_JUSTIFY, 530, )445', r'\1TextSize.w(445, 485)')],
 'CvSpaceShipScreen.py': [
    rx(r'(self\.component(?:Type|Zoom)Width = )60', r'\1TextSize.w(60, 82)'), rx(r'(self\.componentTypeYOffset = )35', r'\1TextSize.w(35, 32)'), rx(r'(self\.componentZoomYOffset = )65', r'\1TextSize.w(65, 64)'), rx(r'(self\.component(?:Type|Zoom)Height = )30', r'\1TextSize.w(30, 32)'),
    rx(r'(self\.componentAddWidth = )60', r'\1TextSize.w(60, 74)'), rx(r'(self\.componentModelXOffset = )(.+)', r'\1\2 + TextSize.w(0, 18)'),
    rx(r'(self\.componentCompletedLabelYOffset = )40', r'\1TextSize.w(40, 36)'), rx(r'(self\.componentRequiredLabelYOffset = )55', r'\1TextSize.w(55, 54)'), rx(r'(self\.componentInProductionLabelYOffset = )70', r'\1TextSize.w(70, 72)')],
 'CvPediaCivilization.py': [rx(r'self\.X_(TECH|UNIT)(, self\.Y_\1, )self\.W_\1,', r'TextSize.w(self.X_\1, 311)\2TextSize.w(self.W_\1, 226),')],
 'CvWonderMovieScreen.py': [rx(r'(self\.Y_TITLE = self\.Y_WINDOW \+ )20', r'\1TextSize.w(20, 12)')], # the film begins 50 below the edge of the window
 'CvIntroMovieScreen.py': [rx(r'("LegalText1", )"<font=1>"', r'\1(TextSize.now > 100 and "<font=0>" or "<font=1>")')], # the copyright text on the picture at the start has no room: font 0 stays small (textsize.rs)
 'CvVictoryScreen.py': [rx(r'(setTableText\(szTable, ([02345]), (?:iRow|iVictoryTitleRow), )(.+?)(, "", WidgetTypes\.WIDGET_GENERAL, -1, -1, CvUtil\.FONT_LEFT_JUSTIFY\))', conditions),
    rx(r'(setTableColumnHeader\(szTable, 0, "", self\.TABLE2_WIDTH_0)\)', r'\1 + TextSize.w(0, -26))'), rx(r'(setTableColumnHeader\(szTable, 1, "", self\.TABLE2_WIDTH_1)\)', r'\1 + TextSize.w(0, 27))'), # the list of resolutions: a name, then "(Requires 1168 of 1884 Total Votes)"
    rx(r'(setTableText\(szTable, 0, iRow, )info\.getDescription\(\), ', r'\1TextSize.fit(info.getDescription(), TextSize.w(723, 697)), '), rx(r'(setTableText\(szTable, 1, iRow, )(localText\.getText\("TXT_KEY_POPUP_ELECTION_OPTION", .*?\)\)\)), ""', r'\1TextSize.fit(\2, TextSize.w(248, 275)), ""')],
 'CvWorldBuilderScreen.py': [rx(r'(screen\.setLabel\("AdvancedStartCostText", "Background", )szText', r'\1TextSize.fit(szText, 186)'), # the panel of "Advanced start" is 228 wide
    rx(r'("WorldBuilderExitButton", szText, "", iX, )iY, 130, 28,', r'\1TextSize.w(iY, iY - 1), 130, TextSize.w(28, 32),')],
 'CvHallOfFameScreen.py': [rx(r'(setTableColumnHeader\(self\.TABLE_ID, (\d), )(localText\.getText\(.+?\))(, )(\d+)\)', r'\1TextSize.f(\3, 2)\4TextSize.hall(\2, \5))')],
 'CvPediaMain.py': [
    rx(r'(setTableText\(tableName, iColumn, iRow, )u"<font=3>" \+ item\[0\] \+ u"</font>"', r'\1TextSize.name(item[0], self.W_ITEMS_PANE, nColumns)'), rx(r'self\.W_ITEMS_PANE(, self\.H_ITEMS_PANE-5)', r'TextSize.pane(self.W_ITEMS_PANE)\1'), rx(r'(\(tableName, i, "", )self\.W_ITEMS_PANE(/nColumns)', r'\1TextSize.pane(self.W_ITEMS_PANE)\2'),
    rx(r'nColumns = 5\n', 'nColumns = TextSize.now > 100 and 3 or 5\n'),
    # Rhye's and Fall: two narrow lists at the left, a scroll bar in the second
    rx(r'(setTableText\(self\.SUBLIST_ID, iColumn, iRow, )u"<font=3>" \+ item\[0\] \+ u"</font>"', r'\1TextSize.name(item[0], self.W_ITEMS_PANE - 36, nColumns)'),
    rx(r'(appendListBoxString\(self\.LIST_ID, )(lChar \+ self\.listCategories\[item\[1\]\])', r'\1TextSize.alike(\2, self.listCategories, self.W_LINKS - 43)'), rx(r'(appendListBoxString\(self\.SUBLIST_ID, )topic\[0\]', r'\1TextSize.fit(topic[0], self.W_ITEMS_PANE - 26, 0, 3)')],
 'CvFinanceAdvisor.py': [rx(r'(screen\.setLabel\(self\.getNextWidgetName\(\), "Background", )(u"<font=3>" \+ localText\.getText\("TXT_KEY_FINANCIAL_ADVISOR_\w+", \(\)\) \+ u?"</font>")(, CvUtil\.FONT_LEFT_JUSTIFY)', r'\1TextSize.fit(\2, self.PANE_WIDTH - 2 * self.TEXT_MARGIN - 34)\3')],
 'CvOptionsScreen.py': [rx(r'(self\.pTabControl\.setSize\()800,600', r'\1TextSize.w(800, 960), TextSize.w(600, 690)'), rx(r'(\t\t# Screen Resolution Dropdown\n)', '''\t\t# Text size
\t\ttab.attachLabel(vbox1, "TextSizeLabel", u"Text Size")
\t\ttab.setControlFlag("TextSizeLabel", "CF_LABEL_DEFAULTSIZE")
\t\ttab.attachDropDown(vbox2, "TextSizeDropdownBox", "TextSizeDropdownBox", TextSize.names(), self.callbackIFace, "handleTextSizeDropdownInput", "TextSizeDropdownBox", TextSize.chosen())
\t\ttab.setLayoutFlag("TextSizeDropdownBox", "LAYOUT_LEFT")

\\1''')],
 'CvOptionsScreenCallbackInterface.py': [rx(r'(def handleResolutionDropdownInput)', 'def handleTextSizeDropdownInput ( argsList ):\n\tiValue, szName = argsList\n\tTextSize.choose(iValue)\n\treturn 1\n\n\\1')],
}
def patch(p, adds):
    s = open(p, encoding='latin-1', newline='').read(); nl = '\r\n' if '\r\n' in s else '\n'
    if 'TextSize' in s: return 'already'
    t = s.replace('\r\n', '\n'); out = []
    for a, b, _ in adds: t, n = re.subn(a, b, t); out.append(n)
    m = re.search(r'^(?:import|from) ', t, re.M); t = t[:m.start()] + 'import TextSize\n' + t[m.start():]
    f = open(p + '.new', 'w', encoding='latin-1', newline=''); f.write(t.replace('\n', nl)); f.close(); os.replace(p + '.new', p); return f'places: {out}'
if __name__ == '__main__':
    open(f'{B}/Assets/Python/TextSize.py', 'w', newline='').write(open('extras/TextSize.py').read().replace('\n', '\r\n'))
    for n, adds in SCREENS.items():
        F = [p for p in glob.glob(f'{B}/**/*.py', recursive=True) if os.path.basename(p) == n]
        if not any('Mods' not in p for p in F): F += [f'{R}/Assets/Python/Screens/{n}']
        for p in sorted(F): print(p[len(R) + 1:], '-', patch(p, adds))
