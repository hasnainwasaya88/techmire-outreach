import AppLayout from '../layouts/AppLayout';

export default function ComingSoon({ section, summary }: { section: string; summary: string }) {
    return (
        <AppLayout title={section}>
            <div className="rounded-lg border border-dashed border-slate-300 bg-white p-10 text-center">
                <p className="text-slate-700">{summary}</p>
                <p className="mt-2 text-sm text-slate-500">Coming in a later milestone.</p>
            </div>
        </AppLayout>
    );
}
