# Shared layouts

## Application shell
The full app uses one React root (`src/App.tsx`) and swaps feature views inside a fixed desktop shell. `AppViewTabs` is the persistent top navigation; a slim status bar is persistent at the bottom. The MP4 branch renders the following complete shell fragment:

```tsx
if (appView === "mp4") {
  return (
    <AppViewContext.Provider value={nav}>
      <div className="h-full w-full flex flex-col min-h-0 relative">
        <Mp4StudioView
          initialGenerationId={mp4StudioGenerationId}
          generations={quickHistoryItems}
          voiceProfiles={voiceProfilesProp}
          onError={setError}
          onToast={(msg) => {
            setToast(msg);
            window.setTimeout(() => setToast(null), 3000);
          }}
          onClose={onClearMp4StudioGenerationId}
        />
        {error && (
          <div className="fixed bottom-4 right-4 max-w-md bg-red-900/80 border border-red-700 text-red-100 px-3 py-2 rounded shadow-lg text-sm cursor-pointer" onClick={() => setError(null)} title="Kliknij aby zamknac">{error}</div>
        )}
        {toast && (
          <div className="fixed bottom-4 left-4 max-w-md bg-emerald-900/80 border border-emerald-700 text-emerald-100 px-3 py-2 rounded shadow-lg text-sm cursor-pointer" onClick={() => setToast(null)} title="Kliknij aby zamknac">{toast}</div>
        )}
      </div>
    </AppViewContext.Provider>
  );
}
```

## Persistent navigation
Full source: see `components.md`, `src/components/AppViewTabs.tsx`.

