import { useMirror } from '@preset.nz/pom';
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuSub,
  ContextMenuSubContent,
  ContextMenuSubTrigger,
  ContextMenuTrigger,
  cn,
  Icons,
} from '@preset.nz/ux-kit';
import { type KeyboardEvent, memo, useEffect, useState } from 'react';
import { useRun } from '../document';
import {
  PAGES_PATH,
  useFreeMaps,
  useHatchingRows,
  useMapLayers,
  useOrder,
  useOrderAt,
  useShownRow,
  useShownRowAt,
} from '../mirror';
import { type Selected, selection, useActiveMapId } from '../selection';
import { useDelete } from './commands';
import { CAMPAIGN_PATH } from './frame';
import { useMapIds } from './maps';
import {
  actionsFor,
  displayName,
  furnitureTopFirst,
  type HatchingLine,
  type HatchingMode,
  type HatchingRow,
  hatchLink,
  isBooklet,
  pageMap,
  type TreeRow,
} from './tree';
import { type DragHandlers, usePageDrag } from './use-page-drag';

const isSelected = (s: Selected, kind: Selected['kind'], id?: string) =>
  s.kind === kind && (id === undefined || ('id' in s && s.id === id));

/** A base map's row as a view lists it: its layers aren't edited there. */
interface FromBase {
  view: string;
  viewPath: string;
  /** The view leaves it out. */
  hidden: boolean;
}

/** A base layer is listed under its own map too, so the selection says which row it is. */
const isRowSelected = (s: Selected, id: string, from?: FromBase) =>
  s.kind === 'layer' && s.id === id && s.view === from?.view;

/**
 * The campaign, its maps and each map's furniture and layers, top first (epic 16 story 2,
 * epic 23 story 1). Furniture is drawn over the grid, so it lists above the layers. The
 * campaign is the panel's heading: there is one per window, so its maps aren't indented under
 * it (Georg, 2026-10-28).
 *
 * Memoised, and read through selectors: the app re-renders on every edit, the panel only when
 * something it shows changes.
 */
export const ScenePanel = memo(function ScenePanel() {
  const campaign = useShownRowAt(CAMPAIGN_PATH);
  const maps = useMapIds();
  const selected = selection.use();
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div role="tree" aria-label="Scene" className="min-h-0 flex-1 overflow-y-auto px-1 pt-2 pb-2">
        {campaign && (
          <Item
            row={campaign}
            depth={0}
            selected={isSelected(selected, 'campaign')}
            onSelect={selection.selectCampaign}
            icon={<Icons.BookOpen />}
            heading
          />
        )}
        {isBooklet(campaign) ? (
          <Pages maps={maps} selected={selected} />
        ) : (
          maps.map((id) => <MapItem key={id} id={id} selected={selected} />)
        )}
        {maps.length === 0 && (
          <p className="px-3 py-2 text-muted-foreground text-xs">No maps yet. Map ▸ New Map.</p>
        )}
      </div>
      <HatchingSection selected={selected} named={maps.length > 1} />
    </div>
  );
});

/**
 * A booklet's pages, cover first and back last, each with its map under it (epic 32 story 4).
 * The maps on no page follow under their own heading, so every map stays in reach, and one is
 * dragged from there onto a page.
 */
function Pages({ maps, selected }: { maps: readonly string[]; selected: Selected }) {
  const ids = useOrderAt(PAGES_PATH, 'pages');
  const free = useFreeMaps(maps);
  const run = useRun();
  const mirror = useMirror();
  const drag = usePageDrag((map, page) => {
    const at = mirror.node(page)?.path;
    const path = mirror.node(map)?.path;
    if (!at || !path) return;
    run('page.set-map', { at, map: path });
    selection.selectPage(page);
  });
  return (
    <>
      {ids.map((id) => (
        <PageItem key={id} id={id} free={free} selected={selected} dropping={drag.over === id} />
      ))}
      {free.length > 0 && (
        // biome-ignore lint/a11y/useSemanticElements: a group inside a tree
        <div
          role="group"
          aria-label="Not on a page"
          className="mt-2 border-sidebar-border border-t pt-1"
        >
          <p className="px-2 py-1 text-muted-foreground text-xs">Not on a page</p>
          {free.map((map) => (
            <MapItem key={map.id} id={map.id} selected={selected} drag={drag.handlers(map.id)} />
          ))}
        </div>
      )}
    </>
  );
}

function PageItem({
  id,
  free,
  selected,
  dropping,
}: {
  id: string;
  free: readonly TreeRow[];
  selected: Selected;
  /** A dragged map is over this page: it goes here when let go. */
  dropping: boolean;
}) {
  const row = useShownRow(id);
  const run = useRun();
  const mirror = useMirror();
  if (!row) return null;
  const map = pageMap(row);
  const setMap = (path: string | null) => run('page.set-map', { at: row.path, map: path });
  return (
    <div
      data-drop-page={id}
      className={cn('rounded-sm', dropping && 'ring-1 ring-ring ring-inset')}
    >
      <Item
        row={row}
        depth={0}
        selected={isSelected(selected, 'page', id)}
        onSelect={() => selection.selectPage(id)}
        icon={<Icons.File />}
        menu={
          <ContextMenuSub>
            <ContextMenuSubTrigger>Map</ContextMenuSubTrigger>
            <ContextMenuSubContent>
              {free.map((m) => (
                <ContextMenuItem key={m.id} onClick={() => setMap(m.path)}>
                  {displayName(m, mirror.schema)}
                </ContextMenuItem>
              ))}
              {free.length > 0 && <ContextMenuSeparator />}
              <ContextMenuItem disabled={map === null} onClick={() => setMap(null)}>
                No Map
              </ContextMenuItem>
            </ContextMenuSubContent>
          </ContextMenuSub>
        }
      />
      {map && <MapItem id={map} selected={selected} depth={1} />}
    </div>
  );
}

function MapItem({
  id,
  selected,
  depth = 0,
  drag,
}: {
  id: string;
  selected: Selected;
  depth?: number;
  /** A map on no page is dragged by its row onto one. */
  drag?: DragHandlers;
}) {
  const row = useShownRow(id);
  const layers = useMapLayers(id);
  const base = useShownRow(row?.refs?.base?.node);
  const mirror = useMirror();
  const furniture = useOrder(id, 'furniture');
  const [open, setOpen] = useState(true);
  if (!row) return null;
  const fromBase = (layer: string): FromBase | undefined => {
    const l = layers.find((x) => x.id === layer);
    return l?.base ? { view: id, viewPath: row.path, hidden: l.hidden } : undefined;
  };
  return (
    <>
      <Item
        row={row}
        depth={depth}
        selected={isSelected(selected, 'map', id)}
        onSelect={() => selection.selectMap(id)}
        icon={<Icons.MapTrifold />}
        expanded={open}
        onToggleExpanded={() => setOpen((o) => !o)}
        viewOf={base && displayName(base, mirror.schema)}
        drag={drag}
      />
      {open && furniture.length > 0 && (
        // Its own section: a rule under it parts it from the layers. A group of tree items is
        // ARIA's tree pattern, not a form's fieldset.
        // biome-ignore lint/a11y/useSemanticElements: a group inside a tree
        <div
          role="group"
          aria-label="Furniture"
          className="mb-0.5 border-sidebar-border border-b pb-0.5"
        >
          {furnitureTopFirst({ ...row, orders: { furniture: [...furniture] } }).map((nodeId) => (
            <LayerItem
              key={nodeId}
              id={nodeId}
              selected={selected}
              icon={<Icons.TextT />}
              depth={depth + 1}
            />
          ))}
        </div>
      )}
      {open &&
        layers.map((l) => (
          <LayerItem
            key={l.id}
            id={l.id}
            selected={selected}
            depth={depth + 1}
            from={fromBase(l.id)}
          />
        ))}
    </>
  );
}

// Geometry of the guide: a row's icon sits 30 px in from its left padding (16 caret slot, 6 gap,
// 8 to the icon's centre); a child is indented 20 px, so the line has room to turn.
const CHILD_INDENT = 20;

/**
 * The hatches of the map that is drawn, under the list and in view however long the list is.
 * One section for the panel: a booklet lists a map per page, and a section under each buried
 * the pages (Georg, 2026-12-24). With several maps the heading says whose hatches they are.
 */
function HatchingSection({ selected, named }: { selected: Selected; named: boolean }) {
  const id = useActiveMapId();
  const map = useShownRow(id);
  const layers = useMapLayers(id);
  const mirror = useMirror();
  const [mode, setMode] = useState<HatchingMode>('hatch');
  const [folded, setFolded] = useState<ReadonlySet<string>>(new Set());
  const hatching = useHatchingRows(
    layers.map((l) => l.id),
    mode,
    folded,
  );
  if (!map || hatching.length === 0) return null;
  const fromBase = (layer: string): FromBase | undefined => {
    const l = layers.find((x) => x.id === layer);
    return l?.base ? { view: map.id, viewPath: map.path, hidden: l.hidden } : undefined;
  };
  const toggleFold = (layer: string) =>
    setFolded((f) => {
      const next = new Set(f);
      if (!next.delete(layer)) next.add(layer);
      return next;
    });
  return (
    // biome-ignore lint/a11y/useSemanticElements: a labelled part of the panel, not a form's fieldset
    <div
      role="group"
      aria-label="Hatching"
      className="flex max-h-2/5 shrink-0 flex-col border-sidebar-border border-t px-1 pt-1 pb-2"
    >
      <div className="flex items-center justify-between gap-2 py-1 pr-1 pl-2">
        <p className="min-w-0 truncate text-muted-foreground text-xs">
          Hatching{named && ` on ${displayName(map, mirror.schema)}`}
        </p>
        <HatchingModeToggle mode={mode} onChange={setMode} />
      </div>
      <div role="tree" aria-label="Hatching" className="min-h-0 overflow-y-auto">
        {hatching.map((h) => (
          <HatchingItem
            key={h.key}
            hatching={h}
            selected={selected}
            depth={0}
            from={fromBase(h.layer)}
            open={!folded.has(h.layer)}
            onToggle={() => toggleFold(h.layer)}
          />
        ))}
      </div>
    </div>
  );
}

/**
 * A row of the Hatching section: a parent with its fold arrow, or a child under it with a line
 * from the centre of the parent's icon to the child's icon. Selecting acts on the layer, so
 * the layer list shows it too. Only the layer list's row takes the tab stop.
 */
function HatchingItem({
  hatching,
  selected,
  depth,
  open,
  onToggle,
  from,
}: {
  hatching: HatchingRow;
  selected: Selected;
  depth: number;
  from?: FromBase;
  open: boolean;
  onToggle: () => void;
}) {
  const row = useShownRow(hatching.layer);
  if (!row) return null;
  const child = hatching.role === 'child';
  const pad = 4 + depth * 12;
  return (
    <Item
      row={row}
      depth={depth}
      indent={child ? pad + CHILD_INDENT : pad}
      guide={hatching.line && { line: hatching.line, left: pad + 29.5 }}
      tabbable={false}
      from={from}
      selected={isRowSelected(selected, hatching.layer, from)}
      onSelect={() => selection.selectLayer(hatching.layer, from?.view)}
      icon={<Icons.Stack />}
      expanded={hatching.foldable ? open : undefined}
      onToggleExpanded={hatching.foldable ? onToggle : undefined}
    />
  );
}

/** The two-state switch at the end of the Hatching heading. */
function HatchingModeToggle({
  mode,
  onChange,
}: {
  mode: HatchingMode;
  onChange: (m: HatchingMode) => void;
}) {
  const option = (m: HatchingMode, label: string, icon: React.ReactNode) => (
    <button
      type="button"
      title={label}
      aria-label={label}
      aria-pressed={mode === m}
      onClick={() => onChange(m)}
      className={cn(
        'grid size-5 place-items-center rounded-sm hover:text-foreground [&_svg]:size-3.5',
        mode === m ? 'bg-sidebar-accent text-sidebar-accent-foreground' : 'text-muted-foreground',
      )}
    >
      {icon}
    </button>
  );
  return (
    <span className="flex gap-0.5">
      {option('hatch', 'By hatch', <Icons.Stack />)}
      {option('source', 'By source', <Icons.TreeStructure />)}
    </span>
  );
}

/** A layer or a piece of furniture: both select as a layer, so the inspector and Edit follow. */
function LayerItem({
  id,
  selected,
  icon = <Icons.Stack />,
  depth = 1,
  from,
}: {
  id: string;
  selected: Selected;
  icon?: React.ReactNode;
  depth?: number;
  from?: FromBase;
}) {
  const row = useShownRow(id);
  const mirror = useMirror();
  const source = useShownRow(row?.type === 'hatch' ? row.refs?.source?.node : null);
  const places = useOrder(id, 'locations');
  const [open, setOpen] = useState(true);
  // a place picked on the map shows its row, also in a folded layer
  const picked = places.find((p) => isRowSelected(selected, p, from));
  useEffect(() => {
    if (picked) setOpen(true);
  }, [picked]);
  if (!row) return null;
  const link = hatchLink(row, source, mirror.schema);
  const foldable = places.length > 0;
  return (
    <>
      <Item
        row={row}
        depth={depth}
        title={link?.title}
        expanded={foldable ? open : undefined}
        onToggleExpanded={foldable ? () => setOpen((o) => !o) : undefined}
        from={from}
        selected={isRowSelected(selected, id, from)}
        onSelect={() => selection.selectLayer(id, from?.view)}
        icon={from ? <Icons.Link /> : row.type === 'locations' ? <Icons.MapPinArea /> : icon}
      />
      {open &&
        places.map((place) => (
          <LocationItem key={place} id={place} selected={selected} depth={depth + 1} from={from} />
        ))}
    </>
  );
}

/** A place, under its locations layer in that layer's order (epic 28); selects as a layer does. */
function LocationItem({
  id,
  selected,
  depth,
  from,
}: {
  id: string;
  selected: Selected;
  depth: number;
  from?: FromBase;
}) {
  const row = useShownRow(id);
  if (!row) return null;
  return (
    <Item
      row={row}
      depth={depth}
      from={from}
      selected={isRowSelected(selected, id, from)}
      onSelect={() => selection.selectLayer(id, from?.view)}
      icon={<Icons.MapPin />}
    />
  );
}

/**
 * The guide between a Hatching parent and a child, from 1 px under the parent's icon (the row
 * above is 28 px tall) at its horizontal centre, to 2 px before the child's icon at its vertical
 * centre. The vertical runs on through the row for a first or middle child.
 */
function Guide({ line, left }: { line: HatchingLine; left: number }) {
  const stroke = 'pointer-events-none absolute box-border border-sidebar-border';
  const turns = line === 'only' || line === 'last';
  const top = line === 'only' ? -5 : line === 'first' ? -5 : 0;
  const height = line === 'only' ? 19.5 : line === 'last' ? 14.5 : line === 'first' ? 33 : 28;
  return (
    <>
      <span
        aria-hidden
        className={cn(stroke, 'border-l', turns && 'rounded-bl-[3px] border-b')}
        style={{ left, top, width: turns ? CHILD_INDENT - 10 : 1, height }}
      />
      {!turns && (
        <span
          aria-hidden
          className={cn(stroke, 'border-t')}
          style={{ left, top: 13.5, width: CHILD_INDENT - 10, height: 1 }}
        />
      )}
    </>
  );
}

interface ItemProps {
  row: TreeRow;
  depth: number;
  selected: boolean;
  onSelect: () => void;
  icon: React.ReactNode;
  expanded?: boolean;
  onToggleExpanded?: () => void;
  /** The campaign: the panel's heading, set apart from its maps. */
  heading?: boolean;
  /** More context-menu items, after Delete. */
  menu?: React.ReactNode;
  /** The row's tooltip. */
  title?: string;
  /** Left padding in px, instead of the step for `depth`. */
  indent?: number;
  /** Draw the guide from the parent row's icon to this one's (a Hatching child); `left` is the vertical's x. */
  guide?: { line: HatchingLine; left: number };
  /** Whether the row can take the tab stop; false for a second row of a layer already listed. */
  tabbable?: boolean;
  from?: FromBase;
  /** The name of the base map, on a view's own row. */
  viewOf?: string;
  drag?: DragHandlers;
}

function Item({
  row,
  depth,
  selected,
  onSelect,
  icon,
  expanded,
  onToggleExpanded,
  heading,
  menu,
  title,
  indent,
  guide,
  tabbable = true,
  from,
  viewOf,
  drag,
}: ItemProps) {
  const run = useRun();
  const remove = useDelete();
  const mirror = useMirror();
  const offered = actionsFor(row);
  // a base's row only shows or hides, and only the view's own say: never the layer's `visible`.
  // Paper, grid and places have no say there; one hidden on the base just shows that it is.
  const hiddenOnBase = offered.visible === false;
  const viewHides = from && offered.duplicate;
  const actions = from
    ? {
        rename: false,
        duplicate: false,
        delete: false,
        visible: hiddenOnBase ? false : viewHides ? !from.hidden : undefined,
      }
    : offered;
  const eyeOff = from !== undefined && (!viewHides || (hiddenOnBase && !from.hidden));
  const [renaming, setRenaming] = useState(false);
  const name = displayName(row, mirror.schema);

  const commit = (value: string) => {
    setRenaming(false);
    const next = value.trim();
    if (next && next !== name) run('node.rename', { at: row.path, name: next });
  };
  const onKey = (e: KeyboardEvent<HTMLInputElement>) => {
    if (e.key === 'Enter') commit(e.currentTarget.value);
    if (e.key === 'Escape') setRenaming(false);
  };

  return (
    <ContextMenu>
      <ContextMenuTrigger
        render={
          <div
            {...drag}
            role="treeitem"
            title={title}
            aria-selected={selected}
            aria-expanded={expanded}
            tabIndex={selected && tabbable ? 0 : -1}
            onClick={onSelect}
            onKeyDown={(e) => {
              // a focused row, not a global shortcut: Enter or Space selects it
              if (e.key === 'Enter' || e.key === ' ') {
                e.preventDefault();
                onSelect();
              }
            }}
            onDoubleClick={() => {
              if (from) selection.selectLayer(row.id);
              else if (actions.rename) setRenaming(true);
            }}
            onContextMenu={onSelect}
            style={{ paddingLeft: indent ?? 4 + depth * 12 }}
            className={cn(
              'group relative flex h-7 cursor-default items-center gap-1.5 rounded-sm pr-1 text-sm',
              heading && 'mb-1 font-semibold',
              drag && 'select-none',
              selected
                ? 'bg-sidebar-accent text-sidebar-accent-foreground'
                : 'hover:bg-sidebar-accent/50',
            )}
          />
        }
      >
        {guide && <Guide {...guide} />}
        {onToggleExpanded ? (
          <button
            type="button"
            aria-label={expanded ? 'Collapse' : 'Expand'}
            onClick={(e) => {
              e.stopPropagation();
              onToggleExpanded();
            }}
            className="grid size-4 place-items-center text-muted-foreground"
          >
            {expanded ? <Icons.CaretDown size={12} /> : <Icons.CaretRight size={12} />}
          </button>
        ) : (
          <span className="size-4" />
        )}
        <span className="text-muted-foreground [&_svg]:size-4">{icon}</span>
        {renaming ? (
          <input
            // biome-ignore lint/a11y/noAutofocus: renaming starts typing at once
            autoFocus
            defaultValue={name}
            aria-label="Name"
            onKeyDown={onKey}
            onBlur={(e) => commit(e.currentTarget.value)}
            onClick={(e) => e.stopPropagation()}
            className="min-w-0 flex-1 rounded-sm bg-background px-1 outline-none ring-1 ring-ring"
          />
        ) : (
          <span
            className={cn(
              'min-w-0 flex-1 truncate',
              from && 'text-muted-foreground',
              actions.visible === false && 'opacity-50',
            )}
          >
            {name}
            {viewOf && (
              <Icons.Link
                size={12}
                role="img"
                aria-label={`View of ${viewOf}`}
                className="ml-1.5 inline text-muted-foreground"
              />
            )}
          </span>
        )}
        {actions.visible !== undefined && (
          <button
            type="button"
            aria-label={actions.visible ? `Hide ${name}` : `Show ${name}`}
            disabled={eyeOff}
            onClick={(e) => {
              e.stopPropagation();
              if (from) {
                run('map.set-hidden', { at: from.viewPath, layer: row.id, hidden: !from.hidden });
              } else {
                run('node.set-visible', { at: row.path, visible: !actions.visible });
              }
            }}
            className={cn(
              'grid size-6 place-items-center rounded-sm text-muted-foreground hover:text-foreground',
              actions.visible && 'opacity-0 group-hover:opacity-100',
            )}
          >
            {actions.visible ? <Icons.Eye size={14} /> : <Icons.EyeSlash size={14} />}
          </button>
        )}
      </ContextMenuTrigger>
      <ContextMenuContent>
        <ContextMenuItem disabled={!actions.rename} onClick={() => setRenaming(true)}>
          Rename
        </ContextMenuItem>
        <ContextMenuItem
          disabled={!actions.duplicate}
          onClick={() => run('edit.duplicate', { at: row.path })}
        >
          Duplicate
        </ContextMenuItem>
        <ContextMenuItem disabled={!actions.delete} onClick={() => row.path && remove(row.path)}>
          Delete
        </ContextMenuItem>
        {menu && <ContextMenuSeparator />}
        {menu}
      </ContextMenuContent>
    </ContextMenu>
  );
}
