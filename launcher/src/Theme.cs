// SPDX-License-Identifier: GPL-3.0-or-later
// HNH GPT Launcher : l’apparence et les petites fabriques d’éléments. Une nuit bleue, des plaques de verre au bord clair, du blanc pour ce
// qui est choisi, un point turquoise quand tout va bien. Pas de XAML compilé : les styles sont lus d’un texte au démarrage.
//
// Lisibilité d’abord : contraste d’au moins 4,5 pour 1 partout, et un état se reconnaît à sa forme et à ses mots, pas à sa seule couleur.
// Aucun flou ni ombre calculés : ils coûteraient à la carte graphique.
using System;
using System.Linq;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Markup;
using System.Windows.Media;
using System.Windows.Shapes;

namespace Hnh
{
    // Un rectangle aux coins ronds. « Rayon » négatif : les bouts entièrement arrondis, quelle que soit la taille. (Publique : les styles la lisent.)
    public sealed class Plaque : Decorator
    {
        const FrameworkPropertyMetadataOptions Dessin = FrameworkPropertyMetadataOptions.AffectsRender;
        public static readonly DependencyProperty BackgroundProperty = Panel.BackgroundProperty.AddOwner(typeof(Plaque), new FrameworkPropertyMetadata(null, Dessin));
        public static readonly DependencyProperty BorderBrushProperty = Border.BorderBrushProperty.AddOwner(typeof(Plaque), new FrameworkPropertyMetadata(null, Dessin));
        public static readonly DependencyProperty TraitProperty = DependencyProperty.Register("Trait", typeof(double), typeof(Plaque), new FrameworkPropertyMetadata(0.0, Dessin));
        public static readonly DependencyProperty RayonProperty = DependencyProperty.Register("Rayon", typeof(double), typeof(Plaque), new FrameworkPropertyMetadata(-1.0, Dessin));
        public Brush Background { get { return (Brush)GetValue(BackgroundProperty); } set { SetValue(BackgroundProperty, value); } }
        public Brush BorderBrush { get { return (Brush)GetValue(BorderBrushProperty); } set { SetValue(BorderBrushProperty, value); } }
        public double Trait { get { return (double)GetValue(TraitProperty); } set { SetValue(TraitProperty, value); } }
        public double Rayon { get { return (double)GetValue(RayonProperty); } set { SetValue(RayonProperty, value); } }
        protected override void OnRender(DrawingContext dc)
        {
            double l = ActualWidth, h = ActualHeight, t = BorderBrush == null ? 0 : Trait;
            if (l <= 0 || h <= 0) return;
            double r = Math.Min(Rayon < 0 ? double.MaxValue : Rayon, Math.Min(l, h) / 2);
            if (Background != null) dc.DrawRoundedRectangle(Background, null, new Rect(0, 0, l, h), r, r);
            if (t <= 0 || l <= t || h <= t) return;
            var p = new Pen(BorderBrush, t);
            p.Freeze();
            r = Math.Max(0, r - t / 2);
            dc.DrawRoundedRectangle(null, p, new Rect(t / 2, t / 2, l - t, h - t), r, r);
        }
    }

    // La pile d’une carte ne se rogne pas elle-même. À 125 %, Windows arrondit parfois la carte un demi-pixel trop bas ; il rognait alors, sur les côtés aussi, tout ce
    // qui dépasse exprès de la colonne : les bouts ronds de la ligne choisie dans « Mes parties », le bord d’une lettre.
    sealed class PileEntiere : StackPanel
    {
        protected override Geometry GetLayoutClip(Size place) { return ClipToBounds ? base.GetLayoutClip(place) : null; }
    }

    static class Ui
    {
        public const double LargeurNav = 116;       // la place de la capsule d’icônes
        public const double Retrait = 28;           // d’une pastille d’état au texte qui la suit

        const string Xaml = @"
<ResourceDictionary xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml' xmlns:h='clr-namespace:Hnh;assembly=@Moi@'>
  <SolidColorBrush x:Key='Fond' Color='#050B19'/>
  <LinearGradientBrush x:Key='Carte' StartPoint='0,0' EndPoint='0.7,1'>
    <GradientStop Color='#CC1F4C92' Offset='0'/>
    <GradientStop Color='#D1173A73' Offset='0.42'/>
    <GradientStop Color='#D6112A57' Offset='1'/>
  </LinearGradientBrush>
  <LinearGradientBrush x:Key='CarteDense' StartPoint='0,0' EndPoint='0.5,1'>
    <GradientStop Color='#FD1B3F7A' Offset='0'/>
    <GradientStop Color='#FD0D2145' Offset='1'/>
  </LinearGradientBrush>
  <LinearGradientBrush x:Key='BordCarte' StartPoint='0,0' EndPoint='1,1'>
    <GradientStop Color='#8FB4D8FF' Offset='0'/>
    <GradientStop Color='#3D7FB2F2' Offset='0.45'/>
    <GradientStop Color='#665E9BE8' Offset='1'/>
  </LinearGradientBrush>
  <SolidColorBrush x:Key='Volet' Color='#8C0A1734'/>
  <SolidColorBrush x:Key='Bande' Color='#F20B1833'/>
  <SolidColorBrush x:Key='Pastille' Color='#A60A1734'/>
  <SolidColorBrush x:Key='Champ' Color='#21C3DBFF'/>
  <SolidColorBrush x:Key='Creux' Color='#8C061024'/>
  <SolidColorBrush x:Key='Bord' Color='#4087B4F0'/>
  <SolidColorBrush x:Key='Texte' Color='#F3F7FF'/>
  <SolidColorBrush x:Key='Doux' Color='#BECEE8'/>
  <SolidColorBrush x:Key='Accent' Color='#8FC4FF'/>
  <SolidColorBrush x:Key='Cyan' Color='#86E9F7'/>
  <SolidColorBrush x:Key='Bon' Color='#5FF0D4'/>
  <SolidColorBrush x:Key='Alerte' Color='#FFD48E'/>
  <SolidColorBrush x:Key='Mauvais' Color='#FF9C96'/>
  <SolidColorBrush x:Key='Encre' Color='#1B2A44'/>
  <SolidColorBrush x:Key='Voile' Color='#D1030814'/>
  <SolidColorBrush x:Key='Eclat' Color='#1FFFFFFF'/>
  <LinearGradientBrush x:Key='Blanc' StartPoint='0,0' EndPoint='0,1'>
    <GradientStop Color='#FFFFFF' Offset='0'/>
    <GradientStop Color='#EEF2F9' Offset='0.55'/>
    <GradientStop Color='#DAE2EF' Offset='1'/>
  </LinearGradientBrush>
  <LinearGradientBrush x:Key='Neon' StartPoint='0,0' EndPoint='1,0'>
    <GradientStop Color='#5FB0FF' Offset='0'/>
    <GradientStop Color='#A9E0FF' Offset='1'/>
  </LinearGradientBrush>
  <LinearGradientBrush x:Key='NeonDebout' StartPoint='0,0' EndPoint='0,1'>
    <GradientStop Color='#A9E0FF' Offset='0'/>
    <GradientStop Color='#5FB0FF' Offset='1'/>
  </LinearGradientBrush>
  <LinearGradientBrush x:Key='Trait' StartPoint='0,0' EndPoint='1,0'>
    <GradientStop Color='#86E9F7' Offset='0'/>
    <GradientStop Color='#5FB0FF' Offset='1'/>
  </LinearGradientBrush>
  <LinearGradientBrush x:Key='Filet' StartPoint='0,0' EndPoint='1,0'>
    <GradientStop Color='#668FC4FF' Offset='0'/>
    <GradientStop Color='#338FC4FF' Offset='1'/>
  </LinearGradientBrush>
  <LinearGradientBrush x:Key='FiletDebout' StartPoint='0,0' EndPoint='0,1'>
    <GradientStop Color='#668FC4FF' Offset='0'/>
    <GradientStop Color='#1A8FC4FF' Offset='1'/>
  </LinearGradientBrush>
  <LinearGradientBrush x:Key='OngletChoisi' StartPoint='0,0' EndPoint='0,1'>
    <GradientStop Color='#6BA9CDFF' Offset='0'/>
    <GradientStop Color='#3D7FB2F2' Offset='1'/>
  </LinearGradientBrush>
  <LinearGradientBrush x:Key='CapsuleFond' StartPoint='0,0' EndPoint='0,1'>
    <GradientStop Color='#992C74D6' Offset='0'/>
    <GradientStop Color='#8C0E3F92' Offset='0.2'/>
    <GradientStop Color='#8C0A3280' Offset='0.65'/>
    <GradientStop Color='#99124FAE' Offset='1'/>
  </LinearGradientBrush>
  <SolidColorBrush x:Key='Rail' Color='#42488FE8'/>
  <SolidColorBrush x:Key='RailBord' Color='#806AA4F0'/>
  <LinearGradientBrush x:Key='CapsuleBord' StartPoint='0,0' EndPoint='0,1'>
    <GradientStop Color='#CC9CCBFF' Offset='0'/>
    <GradientStop Color='#735E9BE8' Offset='0.35'/>
    <GradientStop Color='#735E9BE8' Offset='0.7'/>
    <GradientStop Color='#C78FC4FF' Offset='1'/>
  </LinearGradientBrush>

  <Style x:Key='Focus'>
    <Setter Property='Control.Template'><Setter.Value><ControlTemplate>
      <Rectangle Margin='-3' RadiusX='14' RadiusY='14' Stroke='#86E9F7' StrokeThickness='2' SnapsToDevicePixels='True'/>
    </ControlTemplate></Setter.Value></Setter>
  </Style>
  <Style x:Key='FocusPilule'>
    <Setter Property='Control.Template'><Setter.Value><ControlTemplate>
      <h:Plaque Margin='-4' BorderBrush='#86E9F7' Trait='2'/>
    </ControlTemplate></Setter.Value></Setter>
  </Style>

  <ControlTemplate x:Key='ModeleBouton' TargetType='Button'>
    <Grid x:Name='g' RenderTransformOrigin='0.5,0.5'>
      <Grid.RenderTransform><ScaleTransform/></Grid.RenderTransform>
      <h:Plaque Background='{TemplateBinding Background}' BorderBrush='{TemplateBinding BorderBrush}' Trait='1'/>
      <h:Plaque x:Name='lueur' Background='{StaticResource Eclat}' Opacity='0' IsHitTestVisible='False'/>
      <ContentPresenter Margin='{TemplateBinding Padding}' HorizontalAlignment='Center' VerticalAlignment='Center'/>
    </Grid>
    <ControlTemplate.Triggers>
      @Bouton@
      <Trigger Property='IsEnabled' Value='False'><Setter Property='Opacity' Value='0.45'/></Trigger>
    </ControlTemplate.Triggers>
  </ControlTemplate>

  <ControlTemplate x:Key='ModeleJouer' TargetType='Button'>
    <Grid x:Name='g' RenderTransformOrigin='0.5,0.5'>
      <Grid.RenderTransform><ScaleTransform/></Grid.RenderTransform>
      <h:Plaque x:Name='halo' Margin='-5' Background='#24A9D0FF' Opacity='0'/>
      <h:Plaque Background='{TemplateBinding Background}' BorderBrush='#B3FFFFFF' Trait='1.2'/>
      <h:Plaque x:Name='lueur' Background='#66FFFFFF' Opacity='0' IsHitTestVisible='False'/>
      <StackPanel Orientation='Horizontal' HorizontalAlignment='Center' VerticalAlignment='Center' Margin='{TemplateBinding Padding}'>
        <Viewbox Height='{TemplateBinding FontSize}' VerticalAlignment='Center' Margin='0,1,16,0'><Canvas Width='14' Height='17.6'><Path Canvas.Left='-6' Canvas.Top='-3.2' Data='M7.1,6.2 C7.1,5.25 7.91,4.79 8.73,5.28 L18.27,11.02 C19.09,11.51 19.09,12.49 18.27,12.98 L8.73,18.72 C7.91,19.21 7.1,18.75 7.1,17.8 Z' Fill='{TemplateBinding Foreground}'/></Canvas></Viewbox>
        <ContentPresenter VerticalAlignment='Center'/>
      </StackPanel>
    </Grid>
    <ControlTemplate.Triggers>
      @Bouton@
      <Trigger Property='IsMouseOver' Value='True'><Setter TargetName='halo' Property='Opacity' Value='1'/></Trigger>
      <Trigger Property='IsKeyboardFocused' Value='True'><Setter TargetName='halo' Property='Opacity' Value='1'/></Trigger>
      <Trigger Property='IsEnabled' Value='False'><Setter Property='Opacity' Value='0.5'/></Trigger>
    </ControlTemplate.Triggers>
  </ControlTemplate>

  <Style TargetType='Button'>
    <Setter Property='Foreground' Value='{StaticResource Texte}'/>
    <Setter Property='Background' Value='{StaticResource Champ}'/>
    <Setter Property='BorderBrush' Value='{StaticResource Bord}'/>
    <Setter Property='BorderThickness' Value='1'/>
    <Setter Property='Padding' Value='18,7,18,8'/>
    <Setter Property='FontSize' Value='14'/>
    <Setter Property='MinHeight' Value='38'/>
    <Setter Property='Margin' Value='0,0,10,8'/>
    <Setter Property='Cursor' Value='Hand'/>
    <Setter Property='HorizontalAlignment' Value='Left'/>
    <Setter Property='FocusVisualStyle' Value='{StaticResource FocusPilule}'/>
    <Setter Property='Template' Value='{StaticResource ModeleBouton}'/>
  </Style>

  <Style x:Key='Principal' TargetType='Button' BasedOn='{StaticResource {x:Type Button}}'>
    <Setter Property='Background' Value='{StaticResource Blanc}'/>
    <Setter Property='BorderBrush' Value='#B3FFFFFF'/>
    <Setter Property='Padding' Value='22,7,22,8'/>
    <Setter Property='Foreground' Value='{StaticResource Encre}'/>
    <Setter Property='FontWeight' Value='SemiBold'/>
  </Style>

  <Style x:Key='Jouer' TargetType='Button' BasedOn='{StaticResource Principal}'>
    <Setter Property='FontFamily' Value='Segoe UI Variable Display, Segoe UI'/>
    <Setter Property='FontWeight' Value='SemiBold'/>
    <Setter Property='FontSize' Value='22'/>
    <Setter Property='MinWidth' Value='196'/>
    <Setter Property='MinHeight' Value='58'/>
    <Setter Property='Padding' Value='30,5,34,7'/>
    <Setter Property='Template' Value='{StaticResource ModeleJouer}'/>
  </Style>

  <Style x:Key='Danger' TargetType='Button' BasedOn='{StaticResource {x:Type Button}}'>
    <Setter Property='BorderBrush' Value='{StaticResource Mauvais}'/>
    <Setter Property='Background' Value='#26FF9C96'/>
    <Setter Property='Foreground' Value='{StaticResource Mauvais}'/>
  </Style>

  <Style x:Key='Lien' TargetType='Button'>
    <Setter Property='Foreground' Value='{StaticResource Doux}'/>
    <Setter Property='FontSize' Value='14.5'/>
    <Setter Property='Cursor' Value='Hand'/>
    <Setter Property='Padding' Value='8,4,8,5'/>
    <Setter Property='Margin' Value='0'/>
    <Setter Property='HorizontalAlignment' Value='Left'/>
    <Setter Property='FocusVisualStyle' Value='{StaticResource FocusPilule}'/>
    <Setter Property='Template'><Setter.Value>
      <ControlTemplate TargetType='Button'>
        <Grid>
          <h:Plaque x:Name='b' Rayon='12' Background='Transparent'/>
          <ContentPresenter Margin='{TemplateBinding Padding}' VerticalAlignment='Center'/>
        </Grid>
        <ControlTemplate.Triggers>
          <Trigger Property='IsMouseOver' Value='True'><Setter TargetName='b' Property='Background' Value='{StaticResource Eclat}'/></Trigger>
          <Trigger Property='IsEnabled' Value='False'><Setter Property='Opacity' Value='0.5'/></Trigger>
        </ControlTemplate.Triggers>
      </ControlTemplate>
    </Setter.Value></Setter>
  </Style>

  <Style x:Key='Rond' TargetType='Button'>
    <Setter Property='Foreground' Value='{StaticResource Texte}'/>
    <Setter Property='Background' Value='{StaticResource CapsuleFond}'/>
    <Setter Property='BorderBrush' Value='{StaticResource CapsuleBord}'/>
    <Setter Property='Width' Value='68'/>
    <Setter Property='Height' Value='68'/>
    <Setter Property='Cursor' Value='Hand'/>
    <Setter Property='FocusVisualStyle' Value='{StaticResource FocusPilule}'/>
    <Setter Property='Template'><Setter.Value>
      <ControlTemplate TargetType='Button'>
        <Grid Background='Transparent'>
          <h:Plaque Background='{TemplateBinding Background}' BorderBrush='{TemplateBinding BorderBrush}' Trait='1.2'/>
          <h:Plaque x:Name='b' Margin='7' Background='{x:Null}'/>
          <ContentPresenter HorizontalAlignment='Center' VerticalAlignment='Center'/>
        </Grid>
        <ControlTemplate.Triggers>
          <Trigger Property='IsMouseOver' Value='True'><Setter TargetName='b' Property='Background' Value='{StaticResource Eclat}'/></Trigger>
          <Trigger Property='IsPressed' Value='True'><Setter TargetName='b' Property='Background' Value='#3DFFFFFF'/></Trigger>
          <Trigger Property='IsEnabled' Value='False'><Setter Property='Opacity' Value='0.45'/></Trigger>
        </ControlTemplate.Triggers>
      </ControlTemplate>
    </Setter.Value></Setter>
  </Style>

  <Style x:Key='BoutonFenetre' TargetType='Button'>
    <Setter Property='Foreground' Value='#DCE8FB'/>
    <Setter Property='Background' Value='#26CFE3FF'/>
    <Setter Property='Width' Value='46'/>
    <Setter Property='Height' Value='38'/>
    <Setter Property='Focusable' Value='True'/>
    <Setter Property='FocusVisualStyle' Value='{StaticResource Focus}'/>
    <Setter Property='Template'><Setter.Value>
      <ControlTemplate TargetType='Button'>
        <Grid Background='Transparent'>
          <h:Plaque x:Name='b' Rayon='12' Background='{TemplateBinding Background}' Opacity='0'/>
          <ContentPresenter HorizontalAlignment='Center' VerticalAlignment='Center'/>
        </Grid>
        <ControlTemplate.Triggers>
          <Trigger Property='IsMouseOver' Value='True'><Setter TargetName='b' Property='Opacity' Value='1'/></Trigger>
          <Trigger Property='IsPressed' Value='True'><Setter TargetName='b' Property='Opacity' Value='0.7'/></Trigger>
          <Trigger Property='Tag' Value='dessus'><Setter TargetName='b' Property='Opacity' Value='1'/></Trigger>
        </ControlTemplate.Triggers>
      </ControlTemplate>
    </Setter.Value></Setter>
  </Style>

  <Style x:Key='Capsule' TargetType='RadioButton'>
    <Setter Property='Foreground' Value='#D7E4F8'/>
    <Setter Property='Width' Value='54'/>
    <Setter Property='Height' Value='54'/>
    <Setter Property='Cursor' Value='Hand'/>
    <Setter Property='FocusVisualStyle' Value='{StaticResource Focus}'/>
    <Setter Property='Template'><Setter.Value>
      <ControlTemplate TargetType='RadioButton'>
        <Grid Background='Transparent'>
          <h:Plaque x:Name='b' Rayon='17' Background='{x:Null}'/>
          <h:Plaque x:Name='c' Rayon='17' Background='{StaticResource OngletChoisi}' BorderBrush='#73BFDCFF' Trait='1' Visibility='Hidden'/>
          <ContentPresenter HorizontalAlignment='Center' VerticalAlignment='Center'/>
        </Grid>
        <ControlTemplate.Triggers>
          <Trigger Property='IsMouseOver' Value='True'><Setter TargetName='b' Property='Background' Value='{StaticResource Eclat}'/></Trigger>
          <Trigger Property='IsChecked' Value='True'><Setter TargetName='c' Property='Visibility' Value='Visible'/></Trigger>
          <Trigger Property='IsEnabled' Value='False'><Setter Property='Opacity' Value='0.45'/></Trigger>
        </ControlTemplate.Triggers>
      </ControlTemplate>
    </Setter.Value></Setter>
  </Style>

  <Style x:Key='Segment' TargetType='RadioButton'>
    <Setter Property='Foreground' Value='{StaticResource Texte}'/>
    <Setter Property='FontSize' Value='15.5'/>
    <Setter Property='Cursor' Value='Hand'/>
    <Setter Property='Padding' Value='14,0,14,2'/>
    <Setter Property='FocusVisualStyle' Value='{StaticResource FocusPilule}'/>
    <Setter Property='Template'><Setter.Value>
      <ControlTemplate TargetType='RadioButton'>
        <Grid Background='Transparent'>
          <h:Plaque x:Name='s' Margin='1' Rayon='{Binding Tag, RelativeSource={RelativeSource TemplatedParent}}' Background='{x:Null}'/>
          <h:Plaque x:Name='b' Rayon='{Binding Tag, RelativeSource={RelativeSource TemplatedParent}}' Background='{StaticResource Blanc}' BorderBrush='#CCFFFFFF' Trait='1' Visibility='Hidden'/>
          <ContentPresenter Margin='{TemplateBinding Padding}' HorizontalAlignment='Center' VerticalAlignment='Center'/>
        </Grid>
        <ControlTemplate.Triggers>
          <Trigger Property='IsMouseOver' Value='True'><Setter TargetName='s' Property='Background' Value='{StaticResource Eclat}'/></Trigger>
          <Trigger Property='IsChecked' Value='True'>
            <Setter TargetName='b' Property='Visibility' Value='Visible'/>
            <Setter Property='Foreground' Value='{StaticResource Encre}'/>
            <Setter Property='FontWeight' Value='SemiBold'/>
          </Trigger>
          <Trigger Property='IsEnabled' Value='False'><Setter Property='Opacity' Value='0.5'/></Trigger>
        </ControlTemplate.Triggers>
      </ControlTemplate>
    </Setter.Value></Setter>
  </Style>

  <Style x:Key='Onglet' TargetType='RadioButton'>
    <Setter Property='Foreground' Value='{StaticResource Doux}'/>
    <Setter Property='FontSize' Value='14.5'/>
    <Setter Property='Cursor' Value='Hand'/>
    <Setter Property='FocusVisualStyle' Value='{StaticResource Focus}'/>
    <Setter Property='Template'><Setter.Value>
      <ControlTemplate TargetType='RadioButton'>
        <Grid Margin='4,2'>
          <h:Plaque x:Name='b' Rayon='14' Background='Transparent'/>
          <DockPanel Margin='14,10,8,10'>
            <Path DockPanel.Dock='Left' Width='18' Height='18' Margin='0,1,10,0' VerticalAlignment='Top' Stretch='Uniform' Data='{Binding Tag, RelativeSource={RelativeSource TemplatedParent}}' Stroke='{TemplateBinding Foreground}' StrokeThickness='1.6' StrokeStartLineCap='Round' StrokeEndLineCap='Round' StrokeLineJoin='Round'/>
            <ContentPresenter VerticalAlignment='Center'/>
          </DockPanel>
        </Grid>
        <ControlTemplate.Triggers>
          <Trigger Property='IsMouseOver' Value='True'><Setter TargetName='b' Property='Background' Value='{StaticResource Eclat}'/></Trigger>
          <Trigger Property='IsChecked' Value='True'>
            <Setter TargetName='b' Property='Background' Value='{StaticResource OngletChoisi}'/>
            <Setter Property='Foreground' Value='{StaticResource Texte}'/>
          </Trigger>
          <Trigger Property='IsEnabled' Value='False'><Setter Property='Opacity' Value='0.45'/></Trigger>
        </ControlTemplate.Triggers>
      </ControlTemplate>
    </Setter.Value></Setter>
  </Style>

  <Style x:Key='Choix' TargetType='RadioButton'>
    <Setter Property='Foreground' Value='{StaticResource Texte}'/>
    <Setter Property='Cursor' Value='Hand'/>
    <Setter Property='Margin' Value='0,0,10,10'/>
    <Setter Property='FocusVisualStyle' Value='{StaticResource Focus}'/>
    <Setter Property='Template'><Setter.Value>
      <ControlTemplate TargetType='RadioButton'>
        <Grid>
          <h:Plaque x:Name='b' Rayon='18' Background='#17C3DBFF' BorderBrush='{StaticResource Bord}' Trait='1'/>
          <h:Plaque x:Name='s' Rayon='18' Background='#2E9CC8FF' BorderBrush='#D9DCEBFF' Trait='1.6' Visibility='Hidden'/>
          <DockPanel Margin='17,14'>
            <Grid DockPanel.Dock='Left' Width='20' Height='20' Margin='0,1,13,0' VerticalAlignment='Top'>
              <Ellipse x:Name='o' Stroke='{StaticResource Doux}' StrokeThickness='1.5'/>
              <Grid x:Name='p' Visibility='Hidden'>
                <Ellipse Fill='{StaticResource Blanc}'/>
                <Path Data='M5.8,10.4 L8.8,13.2 L14.2,6.9' Stroke='{StaticResource Encre}' StrokeThickness='2.1' StrokeStartLineCap='Round' StrokeEndLineCap='Round' StrokeLineJoin='Round'/>
              </Grid>
            </Grid>
            <ContentPresenter/>
          </DockPanel>
        </Grid>
        <ControlTemplate.Triggers>
          <Trigger Property='IsMouseOver' Value='True'><Setter TargetName='b' Property='Background' Value='#2EC3DBFF'/></Trigger>
          <Trigger Property='IsChecked' Value='True'>
            <Setter TargetName='s' Property='Visibility' Value='Visible'/>
            <Setter TargetName='p' Property='Visibility' Value='Visible'/>
            <Setter TargetName='o' Property='Visibility' Value='Hidden'/>
          </Trigger>
          <Trigger Property='IsEnabled' Value='False'><Setter Property='Opacity' Value='0.55'/></Trigger>
        </ControlTemplate.Triggers>
      </ControlTemplate>
    </Setter.Value></Setter>
  </Style>

  <Style TargetType='CheckBox'>
    <Setter Property='Foreground' Value='{StaticResource Texte}'/>
    <Setter Property='FontSize' Value='14.5'/>
    <Setter Property='Cursor' Value='Hand'/>
    <Setter Property='Margin' Value='0,0,0,10'/>
    <Setter Property='FocusVisualStyle' Value='{StaticResource Focus}'/>
    <Setter Property='Template'><Setter.Value>
      <ControlTemplate TargetType='CheckBox'>
        <DockPanel Background='Transparent'>
          <Grid DockPanel.Dock='Left' Width='22' Height='22' Margin='0,0,12,0' VerticalAlignment='Top'>
            <h:Plaque x:Name='c' Rayon='7' Background='{StaticResource Creux}' BorderBrush='#7387B4F0' Trait='1.5'/>
            <h:Plaque x:Name='n' Rayon='7' Background='{StaticResource Blanc}' Visibility='Hidden'/>
            <Path x:Name='v' Data='M6,11.4 L9.6,14.8 L16,7.4' Stroke='{StaticResource Encre}' StrokeThickness='2.4' Visibility='Hidden' StrokeStartLineCap='Round' StrokeEndLineCap='Round' StrokeLineJoin='Round'/>
          </Grid>
          <ContentPresenter VerticalAlignment='Center'/>
        </DockPanel>
        <ControlTemplate.Triggers>
          <Trigger Property='IsMouseOver' Value='True'><Setter TargetName='c' Property='BorderBrush' Value='{StaticResource Accent}'/></Trigger>
          <Trigger Property='IsChecked' Value='True'>
            <Setter TargetName='n' Property='Visibility' Value='Visible'/>
            <Setter TargetName='v' Property='Visibility' Value='Visible'/>
          </Trigger>
          <Trigger Property='IsEnabled' Value='False'><Setter Property='Opacity' Value='0.45'/></Trigger>
        </ControlTemplate.Triggers>
      </ControlTemplate>
    </Setter.Value></Setter>
  </Style>

  <Style x:Key='Interrupteur' TargetType='CheckBox'>
    <Setter Property='Foreground' Value='{StaticResource Texte}'/>
    <Setter Property='FontSize' Value='14.5'/>
    <Setter Property='Cursor' Value='Hand'/>
    <Setter Property='Margin' Value='0,0,0,12'/>
    <Setter Property='FocusVisualStyle' Value='{StaticResource Focus}'/>
    <Setter Property='Template'><Setter.Value>
      <ControlTemplate TargetType='CheckBox'>
        <DockPanel Background='Transparent'>
          <Grid DockPanel.Dock='Right' Width='52' Height='30' Margin='20,0,0,0' VerticalAlignment='Center'>
            <h:Plaque x:Name='piste' Background='{StaticResource Creux}' BorderBrush='#6687B4F0' Trait='1.5'/>
            <h:Plaque x:Name='allume' Background='#4C9FF5' BorderBrush='#99C6E4FF' Trait='1' Visibility='Hidden'/>
            <Ellipse x:Name='rond' Width='22' Height='22' Margin='4,0' HorizontalAlignment='Left' Fill='#C6D5EC'/>
          </Grid>
          <ContentPresenter VerticalAlignment='Center'/>
        </DockPanel>
        <ControlTemplate.Triggers>
          <Trigger Property='IsMouseOver' Value='True'><Setter TargetName='piste' Property='BorderBrush' Value='{StaticResource Accent}'/></Trigger>
          <Trigger Property='IsChecked' Value='True'>
            <Setter TargetName='allume' Property='Visibility' Value='Visible'/>
            <Setter TargetName='rond' Property='HorizontalAlignment' Value='Right'/>
            <Setter TargetName='rond' Property='Fill' Value='#FFFFFF'/>
          </Trigger>
          <Trigger Property='IsEnabled' Value='False'><Setter Property='Opacity' Value='0.45'/></Trigger>
        </ControlTemplate.Triggers>
      </ControlTemplate>
    </Setter.Value></Setter>
  </Style>

  <Style x:Key='Tuile' TargetType='Button' BasedOn='{StaticResource {x:Type Button}}'>
    <Setter Property='Background' Value='#66284473'/>
    <Setter Property='Padding' Value='18,15'/>
    <Setter Property='Margin' Value='0'/>
    <Setter Property='HorizontalAlignment' Value='Stretch'/>
    <Setter Property='FocusVisualStyle' Value='{StaticResource Focus}'/>
    <Setter Property='Template'><Setter.Value>
      <ControlTemplate TargetType='Button'>
        <Grid x:Name='g' RenderTransformOrigin='0.5,0.5'>
          <Grid.RenderTransform><ScaleTransform/></Grid.RenderTransform>
          <h:Plaque Rayon='18' Background='{TemplateBinding Background}' BorderBrush='{TemplateBinding BorderBrush}' Trait='1'/>
          <h:Plaque x:Name='lueur' Rayon='18' Background='{StaticResource Eclat}' Opacity='0' IsHitTestVisible='False'/>
          <DockPanel Margin='{TemplateBinding Padding}'>
            <Path DockPanel.Dock='Right' Margin='14,0,2,0' Width='11' Height='11' Stretch='Uniform' VerticalAlignment='Center' Data='{Binding Tag, RelativeSource={RelativeSource TemplatedParent}}' Stroke='{StaticResource Doux}' StrokeThickness='2' StrokeStartLineCap='Round' StrokeEndLineCap='Round' StrokeLineJoin='Round'/>
            <ContentPresenter VerticalAlignment='{TemplateBinding VerticalContentAlignment}'/>
          </DockPanel>
        </Grid>
        <ControlTemplate.Triggers>
          @Bouton@
          <Trigger Property='IsEnabled' Value='False'><Setter Property='Opacity' Value='0.45'/></Trigger>
        </ControlTemplate.Triggers>
      </ControlTemplate>
    </Setter.Value></Setter>
  </Style>

  <Style x:Key='Rangee' TargetType='Button'>
    <Setter Property='Foreground' Value='{StaticResource Texte}'/>
    <Setter Property='FontSize' Value='15.5'/>
    <Setter Property='Cursor' Value='Hand'/>
    <Setter Property='MinHeight' Value='46'/>
    <Setter Property='Padding' Value='0'/>
    <Setter Property='HorizontalContentAlignment' Value='Stretch'/>
    <Setter Property='FocusVisualStyle' Value='{StaticResource Focus}'/>
    <Setter Property='Template'><Setter.Value>
      <ControlTemplate TargetType='Button'>
        <Grid Background='Transparent'>
          <h:Plaque x:Name='b' Rayon='14' Margin='-10,1' Background='{x:Null}'/>
          <ContentPresenter Margin='{TemplateBinding Padding}' VerticalAlignment='Center'/>
        </Grid>
        <ControlTemplate.Triggers>
          <Trigger Property='IsMouseOver' Value='True'><Setter TargetName='b' Property='Background' Value='{StaticResource Eclat}'/></Trigger>
          <Trigger Property='IsPressed' Value='True'><Setter TargetName='b' Property='Background' Value='#33FFFFFF'/></Trigger>
          <Trigger Property='IsEnabled' Value='False'><Setter Property='Opacity' Value='0.5'/></Trigger>
        </ControlTemplate.Triggers>
      </ControlTemplate>
    </Setter.Value></Setter>
  </Style>

  <Style x:Key='LigneListe' TargetType='ComboBoxItem'>
    <Setter Property='Foreground' Value='{StaticResource Texte}'/>
    <Setter Property='FontSize' Value='14'/>
    <Setter Property='Padding' Value='12,6,16,7'/>
    <Setter Property='Cursor' Value='Hand'/>
    <Setter Property='Template'><Setter.Value>
      <ControlTemplate TargetType='ComboBoxItem'>
        <Border x:Name='fond' CornerRadius='10' Background='Transparent' Padding='{TemplateBinding Padding}'><ContentPresenter/></Border>
        <ControlTemplate.Triggers>
          <Trigger Property='IsSelected' Value='True'><Setter TargetName='fond' Property='Background' Value='#4D7FB2F2'/></Trigger>
          <Trigger Property='IsHighlighted' Value='True'><Setter TargetName='fond' Property='Background' Value='#33FFFFFF'/></Trigger>
        </ControlTemplate.Triggers>
      </ControlTemplate>
    </Setter.Value></Setter>
  </Style>
  <Style x:Key='Liste' TargetType='ComboBox'>
    <Setter Property='Foreground' Value='{StaticResource Texte}'/>
    <Setter Property='FontSize' Value='14'/>
    <Setter Property='MinHeight' Value='38'/>
    <Setter Property='MaxDropDownHeight' Value='340'/>
    <Setter Property='Cursor' Value='Hand'/>
    <Setter Property='FocusVisualStyle' Value='{StaticResource FocusPilule}'/>
    <Setter Property='ItemContainerStyle' Value='{StaticResource LigneListe}'/>
    <Setter Property='Template'><Setter.Value>
      <ControlTemplate TargetType='ComboBox'>
        <Grid x:Name='tout'>
          <ToggleButton Focusable='False' ClickMode='Press' IsChecked='{Binding IsDropDownOpen, RelativeSource={RelativeSource TemplatedParent}, Mode=TwoWay}'>
            <ToggleButton.Template>
              <ControlTemplate TargetType='ToggleButton'>
                <Grid>
                  <h:Plaque x:Name='bord' Background='#A60C1A38' BorderBrush='#6687B4F0' Trait='1'/>
                  <Path HorizontalAlignment='Right' VerticalAlignment='Center' Margin='0,1,16,0' Data='M0,0 L4.5,4.5 L9,0' Stroke='{StaticResource Doux}' StrokeThickness='1.8' StrokeStartLineCap='Round' StrokeEndLineCap='Round' StrokeLineJoin='Round'/>
                </Grid>
                <ControlTemplate.Triggers><Trigger Property='IsMouseOver' Value='True'><Setter TargetName='bord' Property='BorderBrush' Value='{StaticResource Accent}'/></Trigger></ControlTemplate.Triggers>
              </ControlTemplate>
            </ToggleButton.Template>
          </ToggleButton>
          <TextBlock Margin='17,0,36,1' VerticalAlignment='Center' IsHitTestVisible='False' TextTrimming='CharacterEllipsis' Text='{TemplateBinding Text}'/>
          <Popup x:Name='PART_Popup' Placement='Bottom' VerticalOffset='4' IsOpen='{TemplateBinding IsDropDownOpen}' AllowsTransparency='True' Focusable='False' PopupAnimation='Fade'>
            <Border MinWidth='{Binding ActualWidth, RelativeSource={RelativeSource TemplatedParent}}' MaxHeight='{TemplateBinding MaxDropDownHeight}' Background='#0F2246' BorderBrush='#6687B4F0' BorderThickness='1' CornerRadius='16' Padding='6'>
              <ScrollViewer><ItemsPresenter/></ScrollViewer>
            </Border>
          </Popup>
        </Grid>
        <ControlTemplate.Triggers><Trigger Property='IsEnabled' Value='False'><Setter TargetName='tout' Property='Opacity' Value='0.5'/></Trigger></ControlTemplate.Triggers>
      </ControlTemplate>
    </Setter.Value></Setter>
  </Style>
  <Style x:Key='Curseur' TargetType='Thumb'>
    <Setter Property='Template'><Setter.Value>
      <ControlTemplate TargetType='Thumb'>
        <Ellipse Width='20' Height='20' Fill='#FFFFFF' Stroke='#5FB0FF' StrokeThickness='4'/>
      </ControlTemplate>
    </Setter.Value></Setter>
  </Style>
  <Style x:Key='Glissiere' TargetType='RepeatButton'>
    <Setter Property='Focusable' Value='False'/>
    <Setter Property='Template'><Setter.Value>
      <ControlTemplate TargetType='RepeatButton'>
        <Border Background='Transparent' Height='26'><Border Height='6' CornerRadius='3' Background='{TemplateBinding Background}' VerticalAlignment='Center'/></Border>
      </ControlTemplate>
    </Setter.Value></Setter>
  </Style>
  <Style TargetType='Slider'>
    <Setter Property='Cursor' Value='Hand'/>
    <Setter Property='FocusVisualStyle' Value='{StaticResource Focus}'/>
    <Setter Property='Template'><Setter.Value>
      <ControlTemplate TargetType='Slider'>
        <Grid x:Name='tout' Background='Transparent' MinHeight='28'>
          <Track x:Name='PART_Track'>
            <Track.DecreaseRepeatButton><RepeatButton Style='{StaticResource Glissiere}' Background='{StaticResource Neon}' Command='{x:Static Slider.DecreaseLarge}'/></Track.DecreaseRepeatButton>
            <Track.Thumb><Thumb Style='{StaticResource Curseur}'/></Track.Thumb>
            <Track.IncreaseRepeatButton><RepeatButton Style='{StaticResource Glissiere}' Background='#33C3DBFF' Command='{x:Static Slider.IncreaseLarge}'/></Track.IncreaseRepeatButton>
          </Track>
        </Grid>
        <ControlTemplate.Triggers><Trigger Property='IsEnabled' Value='False'><Setter TargetName='tout' Property='Opacity' Value='0.45'/></Trigger></ControlTemplate.Triggers>
      </ControlTemplate>
    </Setter.Value></Setter>
  </Style>

  <Style TargetType='ProgressBar'>
    <Setter Property='Height' Value='10'/>
    <Setter Property='Foreground' Value='{StaticResource Neon}'/>
    <Setter Property='Background' Value='{StaticResource Creux}'/>
    <Setter Property='BorderBrush' Value='{StaticResource Bord}'/>
    <Setter Property='Template'><Setter.Value>
      <ControlTemplate TargetType='ProgressBar'>
        <Grid>
          <Border x:Name='PART_Track' Background='{TemplateBinding Background}' BorderBrush='{TemplateBinding BorderBrush}' BorderThickness='1' CornerRadius='5'/>
          <Grid x:Name='PART_Indicator' HorizontalAlignment='Left'>
            <Border Background='{TemplateBinding Foreground}' CornerRadius='5'/>
            <Border x:Name='reflet' CornerRadius='5'/>
          </Grid>
        </Grid>
      </ControlTemplate>
    </Setter.Value></Setter>
  </Style>

  <!-- 16 : un nombre entier de pixels d’écran à 125 et 150 %. (Sans MinWidth, Windows impose 17 ; à 150 %, le bord droit des cartes tombait sur un demi-pixel.) -->
  <Style TargetType='ScrollBar'>
    <Setter Property='Width' Value='16'/>
    <Setter Property='MinWidth' Value='0'/>
    <Setter Property='Background' Value='Transparent'/>
    <Setter Property='Template'><Setter.Value>
      <ControlTemplate TargetType='ScrollBar'>
        <Grid Background='{TemplateBinding Background}'>
          <Track x:Name='PART_Track' IsDirectionReversed='True'>
            <Track.Thumb><Thumb><Thumb.Template><ControlTemplate TargetType='Thumb'>
              <Border x:Name='t' Background='#4D87B4F0' CornerRadius='3' Margin='3,2,4,2'/>
              <ControlTemplate.Triggers>
                <Trigger Property='IsMouseOver' Value='True'><Setter TargetName='t' Property='Background' Value='#A6A9CDFF'/></Trigger>
              </ControlTemplate.Triggers>
            </ControlTemplate></Thumb.Template></Thumb></Track.Thumb>
          </Track>
        </Grid>
      </ControlTemplate>
    </Setter.Value></Setter>
    <Style.Triggers>
      <Trigger Property='Orientation' Value='Horizontal'>
        <Setter Property='Width' Value='Auto'/>
        <Setter Property='Height' Value='16'/>
        <Setter Property='MinHeight' Value='0'/>
        <Setter Property='Template'><Setter.Value>
          <ControlTemplate TargetType='ScrollBar'>
            <Grid Background='{TemplateBinding Background}'>
              <Track x:Name='PART_Track'>
                <Track.Thumb><Thumb><Thumb.Template><ControlTemplate TargetType='Thumb'><Border Background='#4D87B4F0' CornerRadius='3' Margin='2,3,2,4'/></ControlTemplate></Thumb.Template></Thumb></Track.Thumb>
              </Track>
            </Grid>
          </ControlTemplate>
        </Setter.Value></Setter>
      </Trigger>
    </Style.Triggers>
  </Style>

  <Style TargetType='TextBox'>
    <Setter Property='Foreground' Value='{StaticResource Texte}'/>
    <Setter Property='Background' Value='#A60C1A38'/>
    <Setter Property='BorderBrush' Value='#6687B4F0'/>
    <Setter Property='BorderThickness' Value='1'/>
    <Setter Property='Padding' Value='12,6'/>
    <Setter Property='FontSize' Value='14'/>
    <Setter Property='MinHeight' Value='38'/>
    <Setter Property='CaretBrush' Value='{StaticResource Texte}'/>
    <Setter Property='SelectionBrush' Value='{StaticResource Accent}'/>
    <Setter Property='FocusVisualStyle' Value='{x:Null}'/>
    <Setter Property='Template'><Setter.Value>
      <ControlTemplate TargetType='TextBox'>
        <Border x:Name='b' Background='{TemplateBinding Background}' BorderBrush='{TemplateBinding BorderBrush}' BorderThickness='{TemplateBinding BorderThickness}' CornerRadius='14'>
          <ScrollViewer x:Name='PART_ContentHost' Margin='{TemplateBinding Padding}'/>
        </Border>
        <ControlTemplate.Triggers>
          <Trigger Property='IsKeyboardFocused' Value='True'><Setter TargetName='b' Property='BorderBrush' Value='{StaticResource Cyan}'/></Trigger>
        </ControlTemplate.Triggers>
      </ControlTemplate>
    </Setter.Value></Setter>
  </Style>

  <Style TargetType='ToolTip'>
    <Setter Property='Foreground' Value='{StaticResource Texte}'/>
    <Setter Property='FontFamily' Value='Segoe UI Variable Text, Segoe UI'/>
    <Setter Property='FontSize' Value='13.5'/>
    <Setter Property='MaxWidth' Value='360'/>
    <Setter Property='HasDropShadow' Value='False'/>
    <Setter Property='Template'><Setter.Value>
      <ControlTemplate TargetType='ToolTip'>
        <Border Background='#F20F2246' BorderBrush='#6687B4F0' BorderThickness='1' CornerRadius='12' Padding='13,7,13,8'>
          <ContentPresenter><ContentPresenter.Resources><Style TargetType='TextBlock'><Setter Property='TextWrapping' Value='Wrap'/></Style></ContentPresenter.Resources></ContentPresenter>
        </Border>
      </ControlTemplate>
    </Setter.Value></Setter>
  </Style>
</ResourceDictionary>";

        // Ce que fait un bouton sous la souris et sous le doigt : un voile clair qui vient en fondu, et un léger enfoncement. Sans les
        // animations de Windows : les mêmes états, sans fondu.
        const string BoutonAnime = @"
      <Trigger Property='IsMouseOver' Value='True'>
        <Trigger.EnterActions><BeginStoryboard><Storyboard>
          <DoubleAnimation Storyboard.TargetName='lueur' Storyboard.TargetProperty='Opacity' To='1' Duration='0:0:0.14'/>
        </Storyboard></BeginStoryboard></Trigger.EnterActions>
        <Trigger.ExitActions><BeginStoryboard><Storyboard>
          <DoubleAnimation Storyboard.TargetName='lueur' Storyboard.TargetProperty='Opacity' To='0' Duration='0:0:0.24'/>
        </Storyboard></BeginStoryboard></Trigger.ExitActions>
      </Trigger>
      <Trigger Property='IsPressed' Value='True'>
        <Trigger.EnterActions><BeginStoryboard><Storyboard>
          <DoubleAnimation Storyboard.TargetName='g' Storyboard.TargetProperty='(UIElement.RenderTransform).(ScaleTransform.ScaleX)' To='0.98' Duration='0:0:0.07'/>
          <DoubleAnimation Storyboard.TargetName='g' Storyboard.TargetProperty='(UIElement.RenderTransform).(ScaleTransform.ScaleY)' To='0.98' Duration='0:0:0.07'/>
        </Storyboard></BeginStoryboard></Trigger.EnterActions>
        <Trigger.ExitActions><BeginStoryboard><Storyboard>
          <DoubleAnimation Storyboard.TargetName='g' Storyboard.TargetProperty='(UIElement.RenderTransform).(ScaleTransform.ScaleX)' To='1' Duration='0:0:0.18'/>
          <DoubleAnimation Storyboard.TargetName='g' Storyboard.TargetProperty='(UIElement.RenderTransform).(ScaleTransform.ScaleY)' To='1' Duration='0:0:0.18'/>
        </Storyboard></BeginStoryboard></Trigger.ExitActions>
      </Trigger>";

        const string BoutonFixe = @"
      <Trigger Property='IsMouseOver' Value='True'><Setter TargetName='lueur' Property='Opacity' Value='1'/></Trigger>
      <Trigger Property='IsPressed' Value='True'><Setter TargetName='lueur' Property='Background' Value='#3DFFFFFF'/></Trigger>";

        static ResourceDictionary theme;

        // Lit les styles ; « anime » : avec les fondus des boutons.
        public static ResourceDictionary LireTheme(bool anime)
        {
            string moi = typeof(Plaque).Assembly.GetName().Name;
            return (ResourceDictionary)XamlReader.Parse(Xaml.Replace("@Bouton@", anime ? BoutonAnime : BoutonFixe).Replace("@Moi@", moi).Replace('\'', '"'));
        }

        public static ResourceDictionary Theme
        {
            get { return theme ?? (theme = LireTheme(Ambiance.Permises)); }
        }

        public static Brush B(string cle) { return (Brush)Theme[cle]; }
        public static Style S(string cle) { return (Style)Theme[cle]; }
        public static readonly FontFamily Police = new FontFamily("Segoe UI Variable Text, Segoe UI");
        public static readonly FontFamily Mono = new FontFamily("Consolas");
        // Les titres : la même famille, dessinée pour les grandes tailles.
        public static readonly FontFamily Titres = new FontFamily("Segoe UI Variable Display, Segoe UI");

        static Color Teinte(string cle)
        {
            var b = B(cle) as SolidColorBrush;
            return b != null ? b.Color : Colors.White;
        }

        // La même couleur, plus ou moins transparente.
        static Brush Leger(string cle, double part)
        {
            var b = new SolidColorBrush(Teinte(cle)) { Opacity = part };
            b.Freeze();
            return b;
        }

        public static TextBlock Txt(string texte, double taille = 14.5, string couleur = "Texte", bool gras = false)
        {
            var t = new TexteHnh { Text = texte ?? "", FontSize = taille, Foreground = B(couleur), TextWrapping = TextWrapping.Wrap, LineHeight = Math.Round(taille * 1.45) };
            if (gras) t.FontWeight = FontWeights.SemiBold;
            return t;
        }

        // Un titre. (Le nom et les tailles viennent de l’ancienne police étroite : la taille est ramenée à la même place.)
        public static TextBlock Etroit(string texte, double taille, string couleur = "Texte", bool gras = false)
        {
            double t = Math.Round(taille * (taille > 26 ? 0.84 : 0.88) * 2) / 2;
            return Grand(texte, t, couleur, gras);
        }

        // Un titre à sa vraie taille.
        public static TextBlock Grand(string texte, double taille, string couleur = "Texte", bool gras = true)
        {
            return new TexteHnh
            {
                Text = texte ?? "", FontFamily = Titres, FontSize = taille, FontWeight = gras ? FontWeights.Bold : FontWeights.SemiBold,
                Foreground = B(couleur), TextWrapping = TextWrapping.Wrap, LineHeight = Math.Round(taille * 1.22), LineStackingStrategy = LineStackingStrategy.BlockLineHeight
            };
        }

        // Le titre d’une page, en grand et en blanc, sur la nuit. « dessous » : ce qui l’accompagne (une phrase, des boutons).
        public static FrameworkElement Titre(string texte, params UIElement[] dessous)
        {
            var bloc = new StackPanel { Margin = new Thickness(2, 6, 0, 20) };
            TextBlock t = Grand(Langue.F(texte ?? ""), 38);
            t.HorizontalAlignment = HorizontalAlignment.Left;
            bloc.Children.Add(t);
            if (dessous != null) foreach (UIElement e in dessous) if (e != null) bloc.Children.Add(e);
            return bloc;
        }

        public static TextBlock Section(string texte) { TextBlock t = Grand(texte, 19, "Texte", false); t.Margin = new Thickness(0, 0, 0, 10); return t; }

        public static TextBlock Note(string texte) { TextBlock t = Txt(texte, 14, "Doux"); t.Margin = new Thickness(0, 0, 0, 8); return t; }

        // La phrase qui accompagne le titre d’une page.
        public static FrameworkElement Pastille(string texte)
        {
            TextBlock t = Txt(texte, 15, "Doux");
            t.Margin = new Thickness(1, 6, 0, 0);
            t.MaxWidth = 760;
            t.HorizontalAlignment = HorizontalAlignment.Left;
            return t;
        }

        // Le nom du launcher, et un mot dessous.
        public static FrameworkElement Logo(string nom, string dessous)
        {
            TextBlock t = Grand(nom, 28);
            t.HorizontalAlignment = HorizontalAlignment.Left;
            t.TextWrapping = TextWrapping.NoWrap;
            return Pile(t, Txt(dessous, 13.5, "Doux"));
        }

        public static T Marge<T>(this T e, double gauche, double haut, double droite, double bas) where T : FrameworkElement
        {
            e.Margin = new Thickness(gauche, haut, droite, bas);
            return e;
        }

        // Une carte : une plaque de verre au bord clair, qui regroupe ce qui va ensemble.
        public static Border Carte(params UIElement[] contenu)
        {
            var p = new PileEntiere();
            foreach (UIElement e in contenu) if (e != null) p.Children.Add(e);
            // (Pas de grand vide sous le dernier élément : la carte a déjà son bord intérieur.)
            var bas = p.Children.Count == 0 ? null : p.Children[p.Children.Count - 1] as FrameworkElement;
            if (bas != null && bas.Margin.Bottom > 8) bas.Margin = new Thickness(bas.Margin.Left, bas.Margin.Top, bas.Margin.Right, 2);
            return new Border { Background = B("Carte"), BorderBrush = B("BordCarte"), BorderThickness = new Thickness(1), CornerRadius = new CornerRadius(24), Padding = new Thickness(26, 21, 26, 17), Margin = new Thickness(0, 0, 0, 16), Child = p };
        }

        // La même carte, avec sur son bord gauche un trait de la couleur d’un état.
        public static FrameworkElement AvecBarre(Border carte, string couleur)
        {
            var g = new Grid { Margin = carte.Margin };
            carte.Margin = new Thickness(0);
            g.Children.Add(carte);
            g.Children.Add(new Rectangle { Width = 3, RadiusX = 1.5, RadiusY = 1.5, Fill = B(couleur), HorizontalAlignment = HorizontalAlignment.Left, Margin = new Thickness(0, 24, 0, 24), IsHitTestVisible = false });
            return g;
        }

        public static StackPanel Pile(params UIElement[] contenu)
        {
            var p = new PileEntiere();
            foreach (UIElement e in contenu) if (e != null) p.Children.Add(e);
            return p;
        }

        // Des éléments côte à côte, qui passent à la ligne quand la place manque.
        public static WrapPanel Rangee(params UIElement[] contenu)
        {
            var p = new WrapPanel { Orientation = Orientation.Horizontal };
            foreach (UIElement e in contenu) if (e != null) p.Children.Add(e);
            return p;
        }

        // La même rangée, chaque élément centré en hauteur.
        public static WrapPanel RangeeCentree(params UIElement[] contenu)
        {
            WrapPanel p = Rangee(contenu);
            foreach (UIElement e in p.Children) { var f = e as FrameworkElement; if (f != null) f.VerticalAlignment = VerticalAlignment.Center; }
            return p;
        }

        public static Button Bouton(string texte, Action clic, string style = null, bool actif = true)
        {
            var b = new Button { Content = texte, IsEnabled = actif };
            if (style != null) b.Style = S(style);
            if (clic != null) b.Click += (s, e) => clic();
            return b;
        }

        // (L’ancien bouton avait une lueur floue derrière lui ; celui-ci n’en a pas besoin. Les vieilles pages la demandent encore : elle est vide.)
        public static Grid HaloJouer() { return new Grid { IsHitTestVisible = false, Opacity = 0 }; }

        // Le grand bouton blanc, avec son triangle.
        public static FrameworkElement BoutonJouer(string texte, Action clic, bool actif, FrameworkElement halo)
        {
            Button b = Bouton(texte, clic, "Jouer", actif);
            b.Margin = new Thickness(0);
            var g = new Grid { Margin = new Thickness(0, 0, 16, 10), HorizontalAlignment = HorizontalAlignment.Left, VerticalAlignment = VerticalAlignment.Top };
            g.Children.Add(b);
            return g;
        }

        // ---------- Les états : une forme par état, en plus de sa couleur ----------

        static readonly Geometry Coche = Forme("M4.7,9.5 L7.8,12.5 L13.5,6");
        public const double LongueurCoche = 12.2;       // la longueur du trait de la coche
        static readonly Geometry Croix = Forme("M6,6 L12,12 M12,6 L6,12");
        static readonly Geometry Triangle = Forme("M9,2.4 L16.5,15.2 L1.5,15.2 Z");
        static readonly Geometry Exclamation = Forme("M9,7.2 L9,10.7 M9,13 L9,13.1");

        static Geometry Forme(string trace)
        {
            Geometry g = Geometry.Parse(trace);
            g.Freeze();
            return g;
        }

        static Path Trace(Geometry forme, Brush couleur, double epaisseur)
        {
            return new Path { Data = forme, Stroke = couleur, StrokeThickness = epaisseur, StrokeStartLineCap = PenLineCap.Round, StrokeEndLineCap = PenLineCap.Round, StrokeLineJoin = PenLineJoin.Round };
        }

        // Le dessin d’un état, dans un carré de « cote » : coche (bon), triangle d’attention (limite, à savoir), croix (bloque, échec), anneau
        // (neutre), anneau plein (en cours), anneau pâle (à venir). Pour la coche, « Tag » est son trait (qui peut être tracé).
        public static FrameworkElement Icone(string couleur, double cote = 18)
        {
            var g = new Grid { Width = 18, Height = 18 };
            if (Math.Abs(cote - 18) > 0.01) g.LayoutTransform = new ScaleTransform(cote / 18, cote / 18);
            Brush c = B(couleur);
            switch (couleur)
            {
                case "Bon":
                    g.Children.Add(new Ellipse { Fill = Leger(couleur, 0.2) });
                    Path coche = Trace(Coche, c, 2);
                    g.Children.Add(coche);
                    g.Tag = coche;
                    break;
                case "Alerte":
                    g.Children.Add(new Path { Data = Triangle, Fill = Leger(couleur, 0.16), Stroke = c, StrokeThickness = 1.5, StrokeLineJoin = PenLineJoin.Round });
                    g.Children.Add(Trace(Exclamation, c, 1.9));
                    break;
                case "Mauvais":
                    g.Children.Add(new Ellipse { Fill = Leger(couleur, 0.2) });
                    g.Children.Add(Trace(Croix, c, 2));
                    break;
                case "Accent":
                    g.Children.Add(new Ellipse { Stroke = c, StrokeThickness = 1.6, Margin = new Thickness(1.5) });
                    g.Children.Add(new Ellipse { Fill = c, Margin = new Thickness(5.5) });
                    break;
                default:
                    g.Children.Add(new Ellipse { Stroke = c, StrokeThickness = 1.6, Margin = new Thickness(3.5) });
                    break;
            }
            return g;
        }

        // Une ligne précédée du dessin de son état.
        public static FrameworkElement Puce(string couleur, string texte, double taille = 14.5)
        {
            var d = new DockPanel { Margin = new Thickness(0, 0, 0, 7), LastChildFill = true };
            double cote = taille >= 15.5 ? 20 : 18;
            FrameworkElement icone = Icone(couleur, cote);
            icone.Margin = new Thickness(0, Math.Max(0, Math.Round((Math.Round(taille * 1.45) - cote) / 2)), Retrait - cote, 0);
            icone.VerticalAlignment = VerticalAlignment.Top;
            DockPanel.SetDock(icone, Dock.Left);
            d.Children.Add(icone);
            d.Children.Add(Txt(texte, taille));
            return d;
        }

        // Le titre d’un groupe d’états : son dessin, puis ses mots dans sa couleur. « Tag » : le dessin.
        public static FrameworkElement TitreEtat(string couleur, string texte)
        {
            var d = new DockPanel { Margin = new Thickness(0, 0, 0, 10), LastChildFill = true };
            FrameworkElement icone = Icone(couleur, 24);
            icone.Margin = new Thickness(0, 0, 10, 0);
            icone.VerticalAlignment = VerticalAlignment.Center;
            DockPanel.SetDock(icone, Dock.Left);
            d.Children.Add(icone);
            TextBlock t = Grand(texte, 19, couleur, false);
            t.VerticalAlignment = VerticalAlignment.Center;
            d.Children.Add(t);
            d.Tag = icone;
            return d;
        }

        // Une ligne « nom : valeur », le nom en retrait de couleur douce.
        public static FrameworkElement Champ(string nom, string valeur, string couleur = "Texte")
        {
            var g = new Grid { Margin = new Thickness(0, 0, 0, 6) };
            g.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(168) });
            g.ColumnDefinitions.Add(new ColumnDefinition());
            TextBlock n = Txt(nom, 14.5, "Doux");
            TextBlock v = Txt(valeur, 14.5, couleur);
            Grid.SetColumn(v, 1);
            g.Children.Add(n);
            g.Children.Add(v);
            return g;
        }

        // Un champ de saisie d’un dossier, qui prend la largeur disponible, avec ses boutons à droite.
        public static FrameworkElement Saisie(TextBox champ, params Button[] boutons)
        {
            var d = new DockPanel { Margin = new Thickness(0, 0, 0, 2), LastChildFill = true };
            var p = new StackPanel { Orientation = Orientation.Horizontal };
            foreach (Button b in boutons) { b.Margin = new Thickness(10, 0, 0, 8); p.Children.Add(b); }
            DockPanel.SetDock(p, Dock.Right);
            d.Children.Add(p);
            champ.Margin = new Thickness(0, 0, 0, 8);
            champ.VerticalContentAlignment = VerticalAlignment.Center;
            d.Children.Add(champ);
            return d;
        }

        // Les dessins des pages, dans l’ordre d’avant (les vieilles pages les prennent par leur numéro).
        public static readonly Geometry[] IconesPages =
        {
            Icones.Maison, Icones.Telecharger, Icones.Bouclier, Icones.Parties, Icones.Curseurs, Icones.Clavier, Icones.Feuille, Icones.Lignes, Icones.Ecran
        };
    }
}
