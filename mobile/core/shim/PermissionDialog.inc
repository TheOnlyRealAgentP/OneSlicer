// put in place of PluginAuditManager.cpp's wxHtmlWindow dialog: the same question in the app's message box
class PermissionDialog : public GUI::MessageDialog
{
public:
    PermissionDialog(const PermissionMessage &message, const wxString &title, bool show_tip)
        : MessageDialog(nullptr, message.text, title, wxYES_NO | wxICON_WARNING)
    {
        if (show_tip) show_dsa_button(_L("Don't show this tip again"));
    }
};
