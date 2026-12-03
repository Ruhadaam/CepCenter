import { useMemo } from "react";
import {
  createColumnHelper,
  createPaginatedRowModel,
  createSortedRowModel,
  flexRender,
  rowPaginationFeature,
  rowSortingFeature,
  sortFns,
  tableFeatures,
  useTable,
} from "@tanstack/react-table";
import {
  ArrowUpDown,
  ChevronLeft,
  ChevronRight,
  Plus,
  RotateCcw,
  Search,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import { getColorSwatchStyle } from "@/lib/colors";
import { formatCurrency, formatDate } from "@/lib/format";
import { usePhoneStore } from "@/store/usePhoneStore";
import { PHONE_BRANDS, STORAGE_OPTIONS, type Phone } from "@/types/phone";

const features = tableFeatures({
  rowSortingFeature,
  rowPaginationFeature,
  sortedRowModel: createSortedRowModel(),
  paginatedRowModel: createPaginatedRowModel(),
  sortFns,
});

const columnHelper = createColumnHelper<typeof features, Phone>();

export function StockPhonesTable() {
  const phones = usePhoneStore((s) => s.phones);
  const stockSearch = usePhoneStore((s) => s.stockSearch);
  const brandFilter = usePhoneStore((s) => s.brandFilter);
  const storageFilter = usePhoneStore((s) => s.storageFilter);
  const setStockSearch = usePhoneStore((s) => s.setStockSearch);
  const setBrandFilter = usePhoneStore((s) => s.setBrandFilter);
  const setStorageFilter = usePhoneStore((s) => s.setStorageFilter);
  const resetStockFilters = usePhoneStore((s) => s.resetStockFilters);
  const openDetailDialog = usePhoneStore((s) => s.openDetailDialog);
  const openCreateDialog = usePhoneStore((s) => s.openCreateDialog);

  const inStockPhones = useMemo(
    () => phones.filter((p) => p.status === "IN_STOCK"),
    [phones],
  );

  const filteredPhones = useMemo(() => {
    const q = stockSearch.trim().toLocaleLowerCase("tr-TR");
    return inStockPhones.filter((p) => {
      if (brandFilter !== "all" && p.brand !== brandFilter) return false;
      if (storageFilter !== "all" && p.storageGb !== storageFilter) return false;
      if (q) {
        const haystack =
          `${p.imei} ${p.brand} ${p.model} ${p.color} ${p.storageGb} ${p.purchasedFrom} ${p.purchasedFromFirstName} ${p.purchasedFromLastName} ${p.purchasedFromTc} ${p.notes}`.toLocaleLowerCase(
            "tr-TR",
          );
        if (!haystack.includes(q)) return false;
      }
      return true;
    });
  }, [inStockPhones, stockSearch, brandFilter, storageFilter]);

  const filteredCostTotal = useMemo(
    () => filteredPhones.reduce((sum, p) => sum + p.purchasePrice, 0),
    [filteredPhones],
  );

  const columns = useMemo(
    () =>
      columnHelper.columns([
        columnHelper.accessor("model", {
          header: "Cihaz",
          cell: (info) => {
            const row = info.row.original;
            return (
              <div className="flex items-center gap-2">
                <span className="font-semibold text-foreground">
                  {row.brand} {row.model}
                </span>
                <Badge
                  variant="outline"
                  className="h-4 border-indigo-200/80 bg-indigo-50/70 px-1.5 text-[10px] text-indigo-700 dark:border-indigo-800/60 dark:bg-indigo-950/50 dark:text-indigo-300"
                >
                  {row.condition}
                </Badge>
              </div>
            );
          },
        }),
        columnHelper.accessor("storageGb", {
          header: "Kapasite",
          cell: (info) => (
            <Badge variant="secondary" className="font-medium">
              {info.getValue()}
            </Badge>
          ),
        }),
        columnHelper.accessor("color", {
          header: "Renk",
          cell: (info) => {
            const color = info.getValue();
            return (
              <div className="flex items-center gap-2 text-sm text-foreground">
                <span
                  className="inline-block size-2.5 shrink-0 rounded-full ring-1 ring-slate-900/15"
                  style={{ backgroundColor: getColorSwatchStyle(color) }}
                />
                <span>{color}</span>
              </div>
            );
          },
        }),
        columnHelper.accessor("purchasedAt", {
          header: "Tarih",
          cell: (info) => (
            <span className="text-xs text-muted-foreground tabular-nums">
              {formatDate(info.getValue())}
            </span>
          ),
        }),
        columnHelper.accessor("purchasePrice", {
          header: "Alış",
          cell: (info) => (
            <div className="text-right font-semibold text-foreground tabular-nums">
              {formatCurrency(info.getValue())}
            </div>
          ),
        }),
      ]),
    [],
  );

  const table = useTable(
    {
      features,
      data: filteredPhones,
      columns,
      initialState: {
        pagination: { pageIndex: 0, pageSize: 10 },
      },
    },
    (state) => ({
      sorting: state.sorting,
      pagination: state.pagination,
    }),
  );

  const hasFilters =
    stockSearch.trim() !== "" ||
    brandFilter !== "all" ||
    storageFilter !== "all";

  const rows = table.getRowModel().rows;
  const pageCount = table.getPageCount();
  const pageIndex = table.state.pagination.pageIndex;

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center gap-2">
        <div className="relative min-w-[200px] flex-1 sm:max-w-xs">
          <Search className="pointer-events-none absolute top-1/2 left-2.5 size-4 -translate-y-1/2 text-muted-foreground" />
          <Input
            value={stockSearch}
            onChange={(e) => setStockSearch(e.target.value)}
            placeholder="Ara..."
            className="bg-card pl-8"
          />
        </div>

        <Select
          value={brandFilter}
          onValueChange={(value) => setBrandFilter(value ?? "all")}
        >
          <SelectTrigger className="w-[140px] bg-card">
            <SelectValue placeholder="Marka" />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="all">Marka</SelectItem>
            {PHONE_BRANDS.map((brand) => (
              <SelectItem key={brand} value={brand}>
                {brand}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>

        <Select
          value={storageFilter}
          onValueChange={(value) => setStorageFilter(value ?? "all")}
        >
          <SelectTrigger className="w-[130px] bg-card">
            <SelectValue placeholder="Kapasite" />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="all">Kapasite</SelectItem>
            {STORAGE_OPTIONS.map((gb) => (
              <SelectItem key={gb} value={gb}>
                {gb}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>

        {hasFilters && (
          <Button
            type="button"
            variant="ghost"
            size="sm"
            onClick={resetStockFilters}
          >
            <RotateCcw className="size-3.5" />
            Temizle
          </Button>
        )}
      </div>

      <div className="overflow-hidden rounded-xl border bg-card shadow-[0_1px_2px_oklch(0.25_0.04_260/0.04)]">
        <Table>
          <TableHeader className="bg-secondary/45">
            {table.getHeaderGroups().map((headerGroup) => (
              <TableRow key={headerGroup.id} className="hover:bg-transparent">
                {headerGroup.headers.map((header) => {
                  const canSort = header.column.getCanSort();
                  const isRight = header.column.id === "purchasePrice";
                  return (
                    <TableHead
                      key={header.id}
                      className={isRight ? "text-right" : undefined}
                    >
                      {header.isPlaceholder ? null : canSort ? (
                        <button
                          type="button"
                          onClick={header.column.getToggleSortingHandler()}
                          className={`inline-flex items-center gap-1 font-medium text-foreground/80 transition-colors duration-150 hover:text-primary ${
                            isRight ? "ml-auto" : ""
                          }`}
                        >
                          {flexRender(
                            header.column.columnDef.header,
                            header.getContext(),
                          )}
                          <ArrowUpDown className="size-3.5 text-muted-foreground" />
                        </button>
                      ) : (
                        flexRender(
                          header.column.columnDef.header,
                          header.getContext(),
                        )
                      )}
                    </TableHead>
                  );
                })}
              </TableRow>
            ))}
          </TableHeader>
          <TableBody>
            {rows.length === 0 ? (
              <TableRow className="hover:bg-transparent">
                <TableCell
                  colSpan={columns.length}
                  className="h-32 text-center"
                >
                  <div className="flex flex-col items-center justify-center gap-2 text-muted-foreground">
                    <p className="text-sm font-medium text-foreground">
                      {hasFilters ? "Sonuç bulunamadı" : "Stokta telefon yok"}
                    </p>
                    {!hasFilters && (
                      <Button
                        type="button"
                        size="sm"
                        onClick={openCreateDialog}
                      >
                        <Plus className="size-4" />
                        Telefon Ekle
                      </Button>
                    )}
                  </div>
                </TableCell>
              </TableRow>
            ) : (
              rows.map((row) => (
                <TableRow
                  key={row.id}
                  onClick={() => openDetailDialog(row.original)}
                  className="cursor-pointer transition-colors duration-150 hover:bg-indigo-50/55 dark:hover:bg-indigo-950/25"
                >
                  {row.getAllCells().map((cell) => (
                    <TableCell key={cell.id}>
                      {flexRender(
                        cell.column.columnDef.cell,
                        cell.getContext(),
                      )}
                    </TableCell>
                  ))}
                </TableRow>
              ))
            )}
          </TableBody>
        </Table>
      </div>

      <div className="flex flex-wrap items-center justify-between gap-2 text-xs text-muted-foreground">
        <div className="tabular-nums">
          <strong className="text-foreground">{filteredPhones.length}</strong>{" "}
          cihaz ·{" "}
          <strong className="text-foreground">
            {formatCurrency(filteredCostTotal)}
          </strong>
        </div>
        <div className="flex items-center gap-2">
          <span className="tabular-nums">
            {pageCount === 0 ? 0 : pageIndex + 1} / {pageCount}
          </span>
          <Button
            type="button"
            variant="outline"
            size="icon-sm"
            onClick={() => table.previousPage()}
            disabled={!table.getCanPreviousPage()}
            title="Önceki"
          >
            <ChevronLeft className="size-4" />
          </Button>
          <Button
            type="button"
            variant="outline"
            size="icon-sm"
            onClick={() => table.nextPage()}
            disabled={!table.getCanNextPage()}
            title="Sonraki"
          >
            <ChevronRight className="size-4" />
          </Button>
        </div>
      </div>
    </div>
  );
}
