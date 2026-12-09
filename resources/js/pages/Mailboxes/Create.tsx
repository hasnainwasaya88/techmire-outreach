import MailboxForm from '../../components/MailboxForm';
import AppLayout from '../../layouts/AppLayout';
import type { Preset } from '../../types';

export default function Create({ presets }: { presets: Preset[] }) {
    return (
        <AppLayout title="Connect a mailbox">
            <MailboxForm presets={presets} />
        </AppLayout>
    );
}
