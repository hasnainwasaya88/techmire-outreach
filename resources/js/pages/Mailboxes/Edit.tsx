import MailboxForm from '../../components/MailboxForm';
import AppLayout from '../../layouts/AppLayout';
import type { Mailbox, Preset } from '../../types';

export default function Edit({ mailbox, presets }: { mailbox: Mailbox; presets: Preset[] }) {
    return (
        <AppLayout title={`Edit ${mailbox.email}`}>
            <MailboxForm presets={presets} mailbox={mailbox} />
        </AppLayout>
    );
}
